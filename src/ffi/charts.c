// GTK4 surface for the two gestures and drawing primitives missing in blood-native.
// Blood owns the filtered data, order and metric. Indices are returned one-based.
#include <gtk/gtk.h>
#include <math.h>
#include <stdint.h>
#include <string.h>

typedef struct {
    char *name, *parent, *value;
    double amount, x, y, radius;
    unsigned index;
} Point;
typedef struct {
    GtkWidget *window, *area, *status;
    GArray *items;
    double zoom, dx, dy, start_x, start_y, peak;
    int graph, hover, metric, hourly;
    unsigned selected;
} Chart;

static _Thread_local Chart chart;

static char *copy_text(const char *s, size_t len) {
    return len ? g_utf8_make_valid(s, len) : g_strdup("");
}
static void free_point(gpointer ptr) {
    Point *p = ptr;
    g_free(p->name);
    g_free(p->parent);
    g_free(p->value);
}
void tb_chart_start(uint32_t map, uint32_t metric) {
    if (chart.items) {
        g_array_free(chart.items, TRUE);
        chart.items = NULL;
    }
    chart = (Chart){.graph = map == 1,
                    .hourly = map == 2,
                    .metric = metric,
                    .zoom = 1,
                    .hover = -1,
                    .peak = 1,
                    .items = g_array_new(FALSE, FALSE, sizeof(Point))};
    g_array_set_clear_func(chart.items, free_point);
}
void tb_chart_add(const char *name, size_t nn, const char *parent, size_t pn, const char *value,
                  size_t vn, uint64_t amount) {
    if (!chart.items)
        return;
    Point p = {.name = copy_text(name, nn),
               .parent = copy_text(parent, pn),
               .value = copy_text(value, vn),
               .index = chart.items->len + 1,
               .amount = amount};
    chart.peak = fmax(chart.peak, p.amount);
    g_array_append_val(chart.items, p);
}
static int order(gconstpointer a, gconstpointer b) {
    const Point *x = a, *y = b;
    int d = strcmp(x->parent, y->parent);
    return d ? d : strcmp(x->name, y->name);
}
static void label(cairo_t *cr, const char *s, double x, double y, int width, int size) {
    PangoLayout *l = pango_cairo_create_layout(cr);
    PangoFontDescription *font = pango_font_description_new();
    pango_font_description_set_family(font, "sans");
    pango_font_description_set_absolute_size(font, size * PANGO_SCALE);
    pango_layout_set_font_description(l, font);
    pango_layout_set_text(l, s, -1);
    pango_layout_set_width(l, width * PANGO_SCALE);
    pango_layout_set_ellipsize(l, PANGO_ELLIPSIZE_MIDDLE);
    pango_layout_set_alignment(l, PANGO_ALIGN_CENTER);
    cairo_set_source_rgb(cr, .89, .93, .98);
    cairo_move_to(cr, x - width / 2., y);
    pango_cairo_show_layout(cr, l);
    pango_font_description_free(font);
    g_object_unref(l);
}
static void dot(cairo_t *cr, double x, double y, double r, int color) {
    if (color == 2)
        cairo_set_source_rgb(cr, .99, .74, .33);
    else if (color == 1)
        cairo_set_source_rgb(cr, .62, .60, 1);
    else
        cairo_set_source_rgb(cr, .27, .84, .73);
    cairo_arc(cr, x, y, r, 0, 2 * G_PI);
    cairo_fill(cr);
}
static void draw_map(cairo_t *cr, Chart *c, double width, double height) {
    Point *p = (Point *)c->items->data;
    int count = c->items->len, groups = 0, max_size = 0;
    for (int i = 0; i < count;) {
        int j = i + 1;
        while (j < count && !strcmp(p[i].parent, p[j].parent))
            j++;
        groups++;
        max_size = MAX(max_size, j - i);
        i = j;
    }
    int cols = MIN(groups, MAX(1, ceil(sqrt(groups * width / height))));
    int rows = (groups + cols - 1) / cols;
    double radius = MAX(116., max_size * 23.);
    double cell = 2 * radius + 168;
    double fit = MIN(width / (cols * cell), height / (rows * cell));
    double scale = fit * c->zoom;
    for (int i = 0, g = 0; i < count; g++) {
        int j = i + 1;
        while (j < count && !strcmp(p[i].parent, p[j].parent))
            j++;
        double x = width / 2 + c->dx + (g % cols + .5 - cols * .5) * scale * cell;
        double y = height / 2 + c->dy + (g / cols + .5 - rows * .5) * scale * cell;
        double r = MIN(cell * .38 * scale, MAX(42. * c->zoom, (j - i) * 23. * scale));
        for (int k = i; k < j; k++) {
            double a = 2 * G_PI * (k - i) / (j - i) - G_PI / 2;
            p[k].x = x + r * cos(a);
            p[k].y = y + r * sin(a);
            p[k].radius = CLAMP((3 + 12 * sqrt(p[k].amount / c->peak)) * sqrt(c->zoom), 2,
                                MIN(40., MAX(3., 2.9 * r / (j - i))));
            cairo_set_source_rgba(cr, .56, .67, .86, .48);
            cairo_move_to(cr, x, y);
            cairo_line_to(cr, p[k].x, p[k].y);
            cairo_stroke(cr);
        }
        dot(cr, x, y, CLAMP(r * .25, 5, 18), 1);
        if (r > 23) {
            int span = MIN(166., MAX(96., r * 1.8));
            cairo_set_source_rgb(cr, .22, .20, .42);
            cairo_rectangle(cr, x - span * .5, y - 10, span, 20);
            cairo_fill(cr);
            label(cr, p[i].parent, x, y - 8, span - 2, 12);
        }
        for (int k = i; k < j; k++) {
            if (p[k].x < -100 || p[k].x > width + 100 || p[k].y < -60 || p[k].y > height + 60)
                continue;
            dot(cr, p[k].x, p[k].y, p[k].radius, k == c->hover ? 2 : 0);
            if (r / (j - i) > 30 || k == c->hover)
                label(cr, p[k].name, p[k].x, p[k].y + p[k].radius + 3, 146, 12);
        }
        i = j;
    }
}
static void draw(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer ptr) {
    Chart *c = ptr;
    Point *p = (Point *)c->items->data;
    int n = c->items->len;
    cairo_set_source_rgb(cr, .063, .082, .12);
    cairo_paint(cr);
    if (n == 0 || w < 100 || h < 100)
        return;
    if (c->graph) {
        draw_map(cr, c, w, h);
        return;
    }
    double step = (w - 64.) / n * c->zoom, bottom = h - 47., height = h - 114.;
    for (int i = 0; i <= 4; i++) {
        cairo_set_source_rgb(cr, .16, .2, .26);
        cairo_move_to(cr, 32, bottom - height * i / 4);
        cairo_line_to(cr, w - 32, bottom - height * i / 4);
        cairo_stroke(cr);
    }
    char caption[96];
    if (c->metric == 2)
        snprintf(caption, sizeof caption, "Coste máximo    %.2f US$", c->peak / 1e6);
    else
        snprintf(caption, sizeof caption, "Máximo    %.0f %s", c->peak,
                 c->metric == 1 ? "sesiones" : "tokens");
    label(cr, caption, w * .5, 10, 320, 14);
    int stride = MAX(1, ceil(108 / step));
    for (int i = 0; i < n; i++) {
        double x = 32 + c->dx + (i + .5) * step, bh = height * p[i].amount / c->peak;
        p[i].x = x;
        p[i].y = bottom;
        p[i].radius = step * .5;
        if (x < -step || x > w + step)
            continue;
        double bw = MIN(90., step * .8);
        cairo_set_source_rgb(cr, .24, .79, .72);
        if (i == c->hover)
            cairo_set_source_rgb(cr, .99, .74, .33);
        cairo_rectangle(cr, x - bw / 2, bottom - bh, bw, MAX(bh, 1));
        cairo_fill(cr);
        if (i % stride == 0)
            label(cr, c->hourly && strlen(p[i].name) == 16 ? p[i].name + 11 : p[i].name, x, bottom + 12,
                  100, 12);
    }
}
static int hit(Chart *c, double x, double y) {
    Point *p = (Point *)c->items->data;
    for (int i = (int)c->items->len - 1; i >= 0; i--) {
        if (c->graph ? hypot(x - p[i].x, y - p[i].y) <= p[i].radius + 3
                     : fabs(x - p[i].x) <= p[i].radius)
            return i;
    }
    return -1;
}
static void motion(GtkEventControllerMotion *ctl, double x, double y, gpointer data) {
    Chart *c = data;
    int which = hit(c, x, y);
    if (which == c->hover)
        return;
    c->hover = which;
    const char *hint = c->graph ? "Selecciona un modelo para ver sus sesiones"
                                : "Selecciona una barra para ver sus sesiones";
    if (which >= 0) {
        Point p = g_array_index(c->items, Point, which);
        char *s =
            g_strdup_printf("%s%s%s   ·   %s", p.parent, *p.parent ? "   /   " : "", p.name, p.value);
        gtk_label_set_text(GTK_LABEL(c->status), s);
        g_free(s);
    } else
        gtk_label_set_text(GTK_LABEL(c->status), hint);
    gtk_widget_queue_draw(c->area);
}
static void reset(Chart *c) {
    c->dx = c->dy = 0;
    c->zoom = 1;
    gtk_widget_queue_draw(c->area);
}
static void click(GtkGestureClick *gesture, int n, double x, double y, gpointer data) {
    Chart *c = data;
    if (gtk_gesture_single_get_current_button(GTK_GESTURE_SINGLE(gesture)) == 3) {
        reset(c);
        return;
    }
    int which = hit(c, x, y);
    if (which >= 0 && gtk_gesture_single_get_current_button(GTK_GESTURE_SINGLE(gesture)) == 1) {
        c->selected = g_array_index(c->items, Point, which).index;
        gtk_widget_set_visible(c->window, FALSE);
    }
}
static void start(GtkGestureDrag *gesture, double x, double y, gpointer data) {
    Chart *c = data;
    c->start_x = c->dx;
    c->start_y = c->dy;
}
static void drag(GtkGestureDrag *gesture, double dx, double dy, gpointer data) {
    Chart *c = data;
    c->dx = c->start_x + dx;
    if (c->graph)
        c->dy = c->start_y + dy;
    gtk_widget_queue_draw(c->area);
}
static gboolean zoom(GtkEventControllerScroll *ctl, double dx, double dy, gpointer data) {
    Chart *c = data;
    double z = CLAMP(c->zoom * exp(-dy * .18), 1., 100.);
    GdkEvent *event = gtk_event_controller_get_current_event(GTK_EVENT_CONTROLLER(ctl));
    double x = 0, y = 0;
    if (event && gdk_event_get_position(event, &x, &y)) {
        graphene_point_t src = {(float)x, (float)y}, dest;
        if (gtk_widget_compute_point(c->window, c->area, &src, &dest)) {
            x = dest.x;
            y = dest.y;
        }
    }
    x -= c->graph ? gtk_widget_get_width(c->area) / 2. : 32;
    y -= gtk_widget_get_height(c->area) / 2.;
    c->dx = x - (x - c->dx) * z / c->zoom;
    if (c->graph)
        c->dy = y - (y - c->dy) * z / c->zoom;
    c->zoom = z;
    if (z == 1.)
        reset(c);
    gtk_widget_queue_draw(c->area);
    return TRUE;
}
static gboolean close_chart(GtkWindow *window, gpointer ptr) {
    gtk_widget_set_visible(GTK_WIDGET(window), FALSE);
    return TRUE;
}
uint32_t tb_chart_show(void) {
    Chart *c = &chart;
    if (!c->items)
        return 0;
    GList *windows = gtk_window_list_toplevels();
    c->window = gtk_window_new();
    if (windows)
        gtk_window_set_transient_for(GTK_WINDOW(c->window), GTK_WINDOW(windows->data));
    g_list_free(windows);
    gtk_window_set_modal(GTK_WINDOW(c->window), TRUE);
    gtk_window_set_default_size(GTK_WINDOW(c->window), 990, 680);
    gtk_window_set_title(GTK_WINDOW(c->window), c->graph    ? "Mapa de modelos"
                                                : c->hourly ? "Consumo por hora activa"
                                                            : "Consumo por día activo");
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 10);
    c->status = gtk_label_new(c->graph ? "Selecciona un modelo para ver sus sesiones"
                                       : "Selecciona una barra para ver sus sesiones");
    gtk_label_set_ellipsize(GTK_LABEL(c->status), PANGO_ELLIPSIZE_MIDDLE);
    c->area = gtk_drawing_area_new();
    gtk_widget_set_vexpand(c->area, TRUE);
    gtk_box_append(GTK_BOX(box), c->status);
    gtk_box_append(GTK_BOX(box), c->area);
    gtk_box_append(
        GTK_BOX(box),
        gtk_label_new(
            "Rueda para acercar   ·   Arrastra para mover   ·   Clic derecho para restablecer"));
    gtk_window_set_child(GTK_WINDOW(c->window), box);
    g_array_sort(c->items, order);
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(c->area), draw, c, NULL);
    GtkEventController *move = gtk_event_controller_motion_new();
    GtkGesture *tap = gtk_gesture_click_new(), *pan = gtk_gesture_drag_new();
    GtkEventController *wheel = gtk_event_controller_scroll_new(GTK_EVENT_CONTROLLER_SCROLL_VERTICAL);
    gtk_gesture_single_set_button(GTK_GESTURE_SINGLE(tap), 0);
    g_signal_connect(c->window, "close-request", G_CALLBACK(close_chart), c);
    g_signal_connect(move, "motion", G_CALLBACK(motion), c);
    g_signal_connect(tap, "released", G_CALLBACK(click), c);
    g_signal_connect(pan, "drag-begin", G_CALLBACK(start), c);
    g_signal_connect(pan, "drag-update", G_CALLBACK(drag), c);
    g_signal_connect(wheel, "scroll", G_CALLBACK(zoom), c);
    gtk_widget_add_controller(c->area, move);
    gtk_widget_add_controller(c->area, GTK_EVENT_CONTROLLER(tap));
    gtk_widget_add_controller(c->area, GTK_EVENT_CONTROLLER(pan));
    gtk_widget_add_controller(c->area, wheel);
    gtk_window_present(GTK_WINDOW(c->window));
    while (gtk_widget_get_visible(c->window))
        g_main_context_iteration(NULL, TRUE);
    gtk_window_destroy(GTK_WINDOW(c->window));
    g_array_free(c->items, TRUE);
    c->items = NULL;
    c->window = NULL;
    c->area = NULL;
    c->status = NULL;
    return c->selected;
}
