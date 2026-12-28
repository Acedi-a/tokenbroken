// Synchronous SQLite bridge. Only the private cache gets a writable handle.
#include <limits.h>
#include <sqlite3.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>

static _Thread_local sqlite3 *cache;
static _Thread_local char *output;
static _Thread_local size_t length;

static int open_path(const char *path, size_t n, sqlite3 **db, int flags) {
    if (!n || memchr(path, 0, n))
        return 0;
    char *name = strndup(path, n);
    if (!name)
        return 0;
    int rc = sqlite3_open_v2(name, db, flags, NULL);
    free(name);
    if (rc != SQLITE_OK) {
        sqlite3_close(*db);
        *db = NULL;
        return 0;
    }
    if (sqlite3_busy_timeout(*db, 750) != SQLITE_OK ||
        sqlite3_db_config(*db, SQLITE_DBCONFIG_TRUSTED_SCHEMA, 0, NULL) != SQLITE_OK) {
        sqlite3_close(*db);
        *db = NULL;
        return 0;
    }
    return 1;
}

uint32_t tb_begin(const char *path, size_t n) {
    if (cache)
        return 0;
    mode_t old = umask(0077);
    int ok = open_path(path, n, &cache, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE);
    umask(old);
    if (!ok)
        return 0;
    if (sqlite3_exec(cache,
                     "BEGIN IMMEDIATE;"
                     "CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY,stamp TEXT NOT NULL,usage "
                     "TEXT NOT NULL);"
                     "CREATE TEMP TABLE seen(path TEXT PRIMARY KEY);",
                     NULL, NULL, NULL) == SQLITE_OK)
        return 1;
    sqlite3_close(cache);
    cache = NULL;
    return 0;
}

uint32_t tb_finish(uint32_t commit) {
    if (!cache)
        return 0;
    int rc = sqlite3_exec(cache,
                          commit ? "DELETE FROM files WHERE path NOT IN (SELECT path FROM seen);COMMIT;"
                                 : "ROLLBACK;",
                          NULL, NULL, NULL);
    sqlite3_close(cache);
    cache = NULL;
    return rc == SQLITE_OK;
}

static int statement(const char *sql, const char *path, size_t n, const char *stamp, size_t sn,
                     const char *data, size_t dn) {
    sqlite3_stmt *st = NULL;
    int rc = sqlite3_prepare_v2(cache, sql, -1, &st, NULL);
    if (rc == SQLITE_OK)
        rc = sqlite3_bind_text64(st, 1, path, n, SQLITE_STATIC, SQLITE_UTF8);
    if (rc == SQLITE_OK && stamp)
        rc = sqlite3_bind_text64(st, 2, stamp, sn, SQLITE_STATIC, SQLITE_UTF8);
    if (rc == SQLITE_OK && data)
        rc = sqlite3_bind_text64(st, 3, data, dn, SQLITE_STATIC, SQLITE_UTF8);
    if (rc == SQLITE_OK)
        rc = sqlite3_step(st);
    sqlite3_finalize(st);
    return rc;
}

uint32_t tb_seen(const char *path, size_t n, const char *stamp, size_t sn) {
    if (!cache ||
        statement("INSERT OR IGNORE INTO seen VALUES(?)", path, n, NULL, 0, NULL, 0) != SQLITE_DONE)
        return 2;
    int rc = statement("SELECT 1 FROM files WHERE path=? AND stamp=?", path, n, stamp, sn, NULL, 0);
    return rc == SQLITE_ROW ? 1 : rc == SQLITE_DONE ? 0 : 2;
}

uint32_t tb_save(const char *path, size_t n, const char *stamp, size_t sn, const char *data,
                 size_t dn) {
    return cache && statement("INSERT OR REPLACE INTO files VALUES(?,?,?)", path, n, stamp, sn, data,
                              dn) == SQLITE_DONE;
}

// Queries come exclusively from fixed statements in the Blood readers.
int64_t tb_query(const char *path, size_t n, const char *sql, size_t sn) {
    sqlite3 *db = NULL;
    sqlite3_stmt *st = NULL;
    if (sn > INT_MAX || !open_path(path, n, &db, SQLITE_OPEN_READONLY))
        return -1;
    sqlite3_str *str = sqlite3_str_new(db);
    int rc = sqlite3_prepare_v2(db, sql, (int)sn, &st, NULL);
    if (rc == SQLITE_OK && st) {
        while ((rc = sqlite3_step(st)) == SQLITE_ROW) {
            const char *s = (const char *)sqlite3_column_text(st, 0);
            if (!s)
                continue;
            sqlite3_str_append(str, s, sqlite3_column_bytes(st, 0));
            sqlite3_str_appendchar(str, 1, '\n');
        }
    }
    sqlite3_finalize(st);
    int failed = rc != SQLITE_DONE || sqlite3_str_errcode(str) != SQLITE_OK;
    length = sqlite3_str_length(str);
    sqlite3_free(output);
    output = sqlite3_str_finish(str);
    sqlite3_close(db);
    if (failed) {
        sqlite3_free(output);
        output = NULL;
        length = 0;
        return -1;
    }
    return (int64_t)length;
}
void tb_take(char *dest, size_t n) {
    if (n && n == length && output)
        memcpy(dest, output, n);
    sqlite3_free(output);
    output = NULL;
    length = 0;
}

int64_t tb_now(void) { return (int64_t)time(NULL) * 1000; }
int64_t tb_local_hour(int64_t ms) {
    time_t stamp = ms / 1000;
    struct tm local;
    if (!localtime_r(&stamp, &local))
        return 0;
    return ((local.tm_year + 1900LL) * 10000 + (local.tm_mon + 1) * 100 + local.tm_mday) * 100 +
           local.tm_hour;
}

int64_t tb_since(int64_t ms, uint32_t days) {
    if (!days)
        return 0;
    if (days == 1)
        return ms - 86400000;
    time_t stamp = ms / 1000;
    struct tm dt;
    if (!localtime_r(&stamp, &dt) || days > 36525)
        return 0;
    dt.tm_mday -= (int)days - 1;
    dt.tm_hour = dt.tm_min = dt.tm_sec = 0;
    dt.tm_isdst = -1;
    return (int64_t)mktime(&dt) * 1000;
}

uint64_t tb_canonical(const char *path, size_t len, char *dest, size_t capacity) {
    if (!len || memchr(path, 0, len))
        return 0;
    char *arg = strndup(path, len);
    if (!arg)
        return 0;
    char *resolved = realpath(arg, NULL);
    free(arg);
    if (!resolved)
        return 0;
    size_t size = strlen(resolved);
    if (size <= capacity)
        memcpy(dest, resolved, size);
    free(resolved);
    return size <= capacity ? size : 0;
}

#ifdef __GLIBC__
#include <malloc.h>
#endif
// Drop the temporary SQLite and JSON work buffers before entering the UI loop.
void tb_trim(void) {
#ifdef __GLIBC__
    malloc_trim(0);
#endif
}
