// Cairo surface hosted by the Blood Native GTK button. All report state lives in Blood.
// Only the current snapshot and scaled icons survive a redraw.
#include <gtk/gtk.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

enum { BG=0x08090a, FG=0xf4f5f6, MUTED=0xa5a8ad, LINE=0x26292b, MINT=0x89d8c2, SURF=0x161819 };
enum { COLUMNS=1, ASC=2, MISSING=4, COMPACT=8, BACK=16, EXTRA=32, MAP_AGENT=64, HOURLY=128, FILTERED=256 };
enum { RELOAD=1, MAP, LAYOUT, EXPORT, UNPRICED, CLEAR, PREV, EXTRA_FILTERS, CHART,
       TOKENS, COST, SESSIONS, PERIOD, DATES, DETAILS, OPEN, MODEL, DAY, MAP_KIND, SORT, BUCKET,
       AGENT, SELECT_FILTER, GROUP_AGENT, PROJECT, PROVIDER, SESSION, DRILL, MENU=40 };
typedef struct { const char *key,*title,*file; int color; } Brand;
static const Brand agents[]={
 {"Codex","Codex","codex.png",0xf1f1f1},{"Antigravity","Antigravity","antigravity.png",0xa48bf5},
 {"Pi","Pi","pi.png",0x50b69e},{"Omp","Oh My Pi","omp.png",0xff9e79},
 {"OpenCode","OpenCode","opencode.png",0x64b2da},{"CommandCode","Command Code","commandcode.png",0xed9aac},
 {"Hermes","Hermes Agent","hermes.png",0xe4da90},{"","Otros","providers/generic.svg",MINT}
};
static const Brand providers[]={
 {"openai","OpenAI","openai"},{"anthropic","Anthropic","anthropic"},{"github-copilot","GitHub Copilot","githubcopilot"},
 {"google","Google","google-color"},{"deepseek","DeepSeek","deepseek-color"},{"lmstudio","LM Studio","lmstudio"},
 {"meta","Meta","meta-color"},{"minimax","MiniMax","minimax-color"},{"moonshotai","Moonshot AI","moonshot"},
 {"nvidia","NVIDIA","nvidia-color"},{"openrouter","OpenRouter","openrouter-color"},{"qwen","Qwen","qwen-color"},
 {"xiaomi","Xiaomi","xiaomimimo"},{"z-ai","Z.ai","zai"},{"poolside","Poolside","poolside-color"},
 {"antigravity-acp","Antigravity","antigravity-color"},{"baidu","Baidu","baidu-color"}
};
static const char *all[]={"Todos los proyectos","Todos los agentes","Todos los proveedores","Todos los modelos"};
static const char *periods[]={"Últimas 24 horas","7 días","30 días","90 días","Todo el historial","Personalizado…"};
static const int days[]={1,7,30,90,0};
static const char *groups[]={"Agente","Proveedor","Modelo","Proyecto","Día","Sesión"};
static const int group_codes[]={GROUP_AGENT,PROVIDER,MODEL,PROJECT,DAY,SESSION};
typedef struct { char *name,*provider; int id; double tokens,cost,sessions; uint64_t rep,est,missing; } Row;
typedef struct { double x,y,w,h; } Box;
typedef struct { Box box; int code,index; const char *name; } Hit;
typedef struct { char date[22]; double value[8]; } Slot;
typedef struct {
    GStringChunk *strings;
    GArray *rows,*samples;
    GPtrArray *options[4];
    const char *filter[4],*period,*group;
    int flags,metric,col,count;
    Row agents[8];
    double parts[4],tokens,sessions,cost,saved,missing,known,peak;
} Report;
static Report r;
static struct {
    GtkWidget *area,*button,*popover;
    GHashTable *icons;
    GArray *hits;
    PangoLayout *layout;
    PangoFontDescription *font;
    cairo_t *cr;
    Box table,plot;
    double mx,my,scroll,maxscroll,drag_origin,press_x,press_y;
    int hover,slot,action,arg,focus,dragging,pressed;
    char *selection;
    gboolean scheduled;
} ui={.mx=-1,.my=-1,.hover=-1,.slot=-1,.focus=-1};

static int brand(const char *key){
    for(int i=0;i<7;i++) if(!strcmp(agents[i].key,key))return i;
    return 7;
}
static const Brand *provider(const char *key){
    for(unsigned i=0;i<G_N_ELEMENTS(providers);i++) if(!g_ascii_strcasecmp(providers[i].key,key))return &providers[i];
    return NULL;
}
static const char *provider_name(const char *key){
    const Brand *b=provider(key);return b?b->title:key;
}
static char *store(const char *s,size_t len){return g_string_chunk_insert_len(r.strings,len?s:"",len);}
static void release_report(void){
    if(!r.strings)return;
    g_string_chunk_free(r.strings);
    for(int i=0;i<4;i++) g_ptr_array_free(r.options[i],TRUE);
    g_array_free(r.rows,TRUE);g_array_free(r.samples,TRUE);
}
void tb_panel(uint32_t flags,const char *metric,size_t mn,const char *group,size_t gn,const char *period,size_t pn,
              uint64_t col,uint64_t tokens,uint64_t sessions,double cost,double saved,uint64_t missing,uint64_t known){
    release_report();
    r=(Report){.flags=flags,.col=col,.tokens=tokens,.sessions=sessions,.cost=cost,.saved=saved,.missing=missing,.known=known,
       .strings=g_string_chunk_new(8192),.rows=g_array_new(FALSE,FALSE,sizeof(Row)),.samples=g_array_new(FALSE,FALSE,sizeof(Slot))};
    for(int i=0;i<4;i++)r.options[i]=g_ptr_array_new();
    r.group=store(group,gn); r.period=store(period,pn);
    const char *m=store(metric,mn);
    r.metric=!strcmp(m,"Coste")?COST:!strcmp(m,"Sesiones")?SESSIONS:TOKENS;
    ui.scroll=0;ui.slot=-1;ui.focus=-1;
    if(ui.hits)g_array_set_size(ui.hits,0);
}
void tb_option(uint64_t i,const char *name,size_t n,uint32_t current){
    if(i>=4)return;
    if(current)r.filter[i]=store(name,n);else g_ptr_array_add(r.options[i],store(name,n));
}
static double metric(double t,double c,double s){return r.metric==COST?c:r.metric==SESSIONS?s:t;}
static double val(const Row *row){return metric(row->tokens,row->cost,row->sessions);}
static double total(void){return metric(r.tokens,r.cost,r.sessions);}
void tb_row(const char *name,size_t n,const char *agent,size_t an,const char *provider,size_t pn,
            uint64_t t,uint64_t s,double c,uint64_t rep,uint64_t est,uint64_t miss){
    Row row={store(name,n),store(provider,pn),brand(store(agent,an)),t,c,s,rep,est,miss};
    g_array_append_val(r.rows,row);
}
void tb_agent(const char *agent,size_t an,uint64_t sessions,double cost,uint64_t input,uint64_t read,uint64_t write,uint64_t output){
    if(r.count==8)return;
    int id=brand(store(agent,an));
    r.agents[r.count++]=(Row){.id=id,.sessions=sessions,.cost=cost,.tokens=input+read+write+output};
    r.parts[0]+=input;r.parts[1]+=read;r.parts[2]+=write;r.parts[3]+=output;
}
void tb_sample(const char *agent,size_t an,const char *date,size_t dn,uint64_t tokens,double cost,uint64_t sessions){
    int id=brand(store(agent,an));
    const char *d=store(date,dn);
    Slot *p=r.samples->len?&g_array_index(r.samples,Slot,r.samples->len-1):NULL;
    if(!p||strcmp(p->date,d)) {
        Slot s={0};g_strlcpy(s.date,d,sizeof s.date);g_array_append_val(r.samples,s);
        p=&g_array_index(r.samples,Slot,r.samples->len-1);
    }
    p->value[id]+=metric(tokens,cost,sessions);
    r.peak=fmax(r.peak,p->value[id]);
}
uint64_t tb_argument(void){return ui.arg;}
uint32_t tb_action(void){int a=ui.action;ui.action=0;return a;}
uint64_t tb_selected(char *dst,size_t cap){
    size_t n=ui.selection?strlen(ui.selection):0;if(n&&n<=cap)memcpy(dst,ui.selection,n);return n;
}
static void send(int code,int arg,const char *s){
    if(!code||ui.action)return;
    g_free(ui.selection);ui.selection=g_strdup(s);
    ui.action=code;ui.arg=arg;
    g_signal_emit_by_name(ui.button,"clicked");
}
static const char *fmt(const char *format,...) G_GNUC_PRINTF(1,2);
static const char *fmt(const char *format,...){
    // Ring of short-lived drawing strings. Long-lived labels belong to the report.
    static char scratch[32][256];static unsigned i;
    char *p=scratch[i++%32];va_list args;va_start(args,format);
    g_vsnprintf(p,256,format,args);va_end(args);return p;
}
static const char *number(double value,int decimals){
    char *out=(char*)fmt("%.*f",decimals,value);
    char *point=strchr(out,'.'); if(point)*point=',';
    return out;
}
static const char *compact(double n){
    if(n>=1e9)return fmt("%sB",number(n/1e9,2));
    if(n>=1e6)return fmt("%sM",number(n/1e6,2));
    if(n>=1e3)return fmt("%sk",number(n/1e3,2));
    return number(n,0);
}
static const char *usd(double n){return fmt("%s US$",number(n,2));}
static const char *value(double n){return r.metric==COST?usd(n):compact(n);}
static const char *percent(double n){double share=total()>0?n*100/total():0;
    return share>0&&share<.1?"<0,1 %":fmt("%s %%",number(share,1));}
static void rgb(int color){cairo_set_source_rgb(ui.cr,(color>>16)/255.,(color>>8&255)/255.,(color&255)/255.);}
static void rect(double x,double y,double w,double h,double rad,int color){
    if(w<=0||h<=0)return;
    cairo_t *cr=ui.cr;rgb(color);
    rad=fmin(rad,.5*fmin(w,h));
    if(!rad)cairo_rectangle(cr,x,y,w,h);
    else {
        cairo_new_sub_path(cr);
        cairo_arc(cr,x+w-rad,y+rad,rad,-G_PI/2,0);
        cairo_arc(cr,x+w-rad,y+h-rad,rad,0,G_PI/2);
        cairo_arc(cr,x+rad,y+h-rad,rad,G_PI/2,G_PI);
        cairo_arc(cr,x+rad,y+rad,rad,G_PI,3*G_PI/2);
        cairo_close_path(cr);
    }
    cairo_fill(cr);
}
static void text(const char *s,double x,double y,double w,int size,int color,int bold,int align){
    if(!s||!*s||w<3)return;
    pango_font_description_set_absolute_size(ui.font,size*PANGO_SCALE);
    pango_font_description_set_weight(ui.font,bold?PANGO_WEIGHT_SEMIBOLD:PANGO_WEIGHT_NORMAL);
    pango_layout_set_font_description(ui.layout,ui.font);
    pango_layout_set_width(ui.layout,(int)(w*PANGO_SCALE));
    pango_layout_set_alignment(ui.layout,align<0?PANGO_ALIGN_LEFT:align>0?PANGO_ALIGN_RIGHT:PANGO_ALIGN_CENTER);
    pango_layout_set_text(ui.layout,s,-1);
    rgb(color);cairo_move_to(ui.cr,round(x),round(y-size*.63));pango_cairo_show_layout(ui.cr,ui.layout);
}
#define left(s,x,y,w,z,c,b) text(s,x,y,w,z,c,b,-1)
#define right(s,x,y,w,z,c,b) text(s,x,y,w,z,c,b,1)
#define mid(s,x,y,w,z,c,b) text(s,x,y,w,z,c,b,0)
static GdkPixbuf *icon(const char *file,int size){
    const char *key=fmt("%d:%s",size,file);
    GdkPixbuf *image=g_hash_table_lookup(ui.icons,key);
    if(image)return image;
    const char *dir=g_getenv("TOKENBROKEN_ASSETS");
    char *path=g_build_filename(dir?dir:g_file_test("assets",G_FILE_TEST_IS_DIR)?"assets":"../assets",file,NULL);
    image=gdk_pixbuf_new_from_file_at_scale(path,size*2,size*2,TRUE,NULL);
    g_free(path);
    if(image)g_hash_table_insert(ui.icons,g_strdup(key),image);
    return image;
}
static void image(const char *file,double x,double y,int size){
    GdkPixbuf *p=icon(file,size);if(!p)return;
    cairo_save(ui.cr);cairo_translate(ui.cr,round(x),round(y-size/2.));cairo_scale(ui.cr,.5,.5);
    gdk_cairo_set_source_pixbuf(ui.cr,p,0,0);cairo_paint(ui.cr);cairo_restore(ui.cr);
}
static const char *provider_file(const char *name){
    const Brand *b=provider(name);
    return fmt("providers/%s.svg",b?b->file:"generic");
}
static gboolean contains(Box b,double x,double y){return x>=b.x&&x<b.x+b.w&&y>=b.y&&y<b.y+b.h;}
static gboolean hit(double x,double y,double w,double h,int action,int arg,const char *s){
    Hit target={{x,y,w,h},action,arg,s};
    g_array_append_val(ui.hits,target);
    return contains(target.box,ui.mx,ui.my)||ui.focus==(int)ui.hits->len-1;
}
static void button(const char *s,double x,double y,double w,int action,int arg,int active){
    gboolean hot=hit(x,y,w,32,action,arg,NULL);
    rect(x,y,w,32,7,hot?MINT:active?0x3c675c:LINE);
    rect(x+1,y+1,w-2,30,6,active?0x193830:hot?0x24292a:SURF);
    mid(s,x+4,y+16,w-8,13,active?MINT:FG,active);
}
static void picker(int index,const char *s,double x,double y,double w,const char *file){
    gboolean hot=hit(x,y,w,34,MENU,index,NULL);
    rect(x,y,w,34,7,hot?MINT:LINE);
    rect(x+1,y+1,w-2,32,6,SURF);
    if(file)image(file,x+9,y+17,18);
    left(s,x+(file?34:11),y+17,w-(file?60:38),13,FG,0);
    rgb(MUTED);cairo_set_line_width(ui.cr,1.2);cairo_move_to(ui.cr,x+w-21,y+15);
    cairo_rel_line_to(ui.cr,4,4);cairo_rel_line_to(ui.cr,4,-4);cairo_stroke(ui.cr);
}

static void toolbar(double w) {
    double a=w*.24,b=w*.19,c=w*.23;
    double widths[]={a,b,c,w-a-b-c-24};
    double x=16;
    for(int i=0;i<4;i++){
        const char *s=r.filter[i],*file=NULL;
        if(!*s)s=all[i];
        else if(i==1){int j=brand(s);file=agents[j].file;s=agents[j].title;}
        else if(i==2){file=provider_file(s);s=provider_name(s);}
        picker(i,s,x,10,widths[i],file);
        x+=widths[i]+8;
    }
    picker(4,r.period,16,52,MIN(198,w-540),NULL);
    double end=16+w;
    #define TOOL(title,width,code,on) end-=width;button(title,end,53,width,code,0,on);end-=6
    TOOL("Actualizar",89,RELOAD,0);
    TOOL("Mapa",65,MAP,0);
    TOOL(r.flags&COLUMNS?"Ver vertical":"Ver horizontal",117,LAYOUT,0);
    TOOL("Coste",64,COST,r.metric==COST);
    TOOL("Tokens",68,TOKENS,r.metric==TOKENS);
    TOOL("Más",51,EXTRA_FILTERS,r.flags&EXTRA);
    if(r.flags&FILTERED){TOOL("Limpiar",66,CLEAR,0);}
    if((r.flags&BACK)&&end>258){TOOL("Volver",60,PREV,0);}
    #undef TOOL
}
static void summary(double x,double y,double w,double h){
    left(r.metric==COST&&!r.known?"—":value(total()),x,y+20,w,MIN(37,w/9),FG,1);
    left(fmt("%.0f sesiones%s",r.sessions,r.missing?"   ·   Coste parcial":""),x,y+53,w,13,MUTED,0);
    double pitch=MIN(48.,(h-69)/MAX(1,r.count));
    for(int i=0;i<r.count;i++){
        Row *a=&r.agents[i];const Brand *b=&agents[a->id];double top=y+70+i*pitch;
        gboolean hot=hit(x-4,top,w+8,pitch,AGENT,0,b->key);
        if(hot)rect(x-4,top,w+8,pitch-1,6,SURF);
        rect(x+1,top+11,8,8,4,b->color);
        image(b->file,x+16,top+15,20);
        left(b->title,x+43,top+15,w-155,15,FG,1);
        right(value(val(a)),x+w-115,top+15,114,15,FG,1);
        if(pitch>=36){
            left(fmt("%s   ·   %.0f ses.   ·   %s",percent(val(a)),a->sessions,r.metric==COST?compact(a->tokens):usd(a->cost)),x+1,top+33,w,12,MUTED,0);
        }
    }
}
static void plot(double x,double y,double w,double h) {
    const char *title=r.metric==COST?"Coste equivalente":r.metric==SESSIONS?"Sesiones":"Tokens procesados";
    left(fmt("%s por %s",title,r.flags&HOURLY?"hora":"día"),x,y+13,w-110,16,FG,1);
    gboolean hot=hit(x+w-103,y,103,26,CHART,0,NULL);
    right("Ampliar  ↗",x+w-100,y+13,100,13,hot?FG:MINT,0);
    Box p={x+58,y+43,w-87,h-72};
    ui.plot=p;
    int n=r.samples->len;
    if(!n){mid("Sin datos para estos filtros",x,y+h/2,w,14,MUTED,0);return;}
    double step=p.w/MAX(1,n-1),upper=MAX(1.,r.peak);
    double unit=pow(10,floor(log10(upper)))/2;
    upper=ceil(upper/unit)*unit;
    int ticks=CLAMP((int)p.h/45,2,5);
    for(int i=0;i<=ticks;i++){
        double yy=p.y+p.h*(1.-(double)i/ticks),v=upper*i/ticks;
        rect(p.x,round(yy),p.w,1,0,LINE);
        right(r.metric==COST?fmt("$%s",number(v,v<10?2:0)):compact(v),x-5,yy,55,11,MUTED,0);
    }
    Slot *series=(Slot*)r.samples->data;
    int stride=MAX(1,(int)ceil(86./step));
    for(int i=0;i<n;i++){
        if(i!=n-1&&(i%stride||((n-1-i)*step<73)))continue;
        const char *d=series[i].date;
        const char *shortdate=strlen(d)==16?d+11:strlen(d)==10?fmt("%.2s/%.2s/%.2s",d+8,d+5,d+2):d;
        mid(shortdate,p.x+step*i-37,p.y+p.h+16,74,11,MUTED,0);
    }
    cairo_t *cr=ui.cr;
    cairo_save(cr);
    cairo_rectangle(cr,p.x-2,p.y-4,p.w+4,p.h+6);cairo_clip(cr);
    for(int j=r.count-1;j>=0;j--){
        int id=r.agents[j].id;
        rgb(agents[id].color);
        cairo_set_line_width(cr,1.9);
        for(int i=0;i<n;i++){
            double xx=p.x+i*step,yy=p.y+p.h*(1.-series[i].value[id]/upper);
            if(!i)cairo_move_to(cr,xx,yy);
            else {
                double prev=p.y+p.h*(1.-series[i-1].value[id]/upper);
                if(series[i].value[id]==0&&series[i-1].value[id]==0)cairo_move_to(cr,xx,yy);
                else cairo_curve_to(cr,xx-step*.56,prev,xx-step*.44,yy,xx,yy);
            }
        }
        cairo_stroke(cr);
        if(n==1)rect(p.x-3,p.y+p.h*(1-series[0].value[id]/upper)-3,6,6,3,agents[id].color);
    }
    cairo_restore(cr);
    if(contains(p,ui.mx,ui.my)){
        int k=CLAMP((int)round((ui.mx-p.x)/step),0,n-1);
        rect(p.x+step*k,p.y,1,p.h,0,MUTED);
        double tw=MIN(234.,w-20),tx=CLAMP(ui.mx+18+tw>x+w?ui.mx-tw-16:ui.mx+18,x,x+w-tw);
        double th=34+21*r.count,ty=MAX(p.y,MIN(ui.my-22,p.y+p.h-th));
        rect(tx,ty,tw,th,9,LINE);rect(tx+1,ty+1,tw-2,th-2,8,0x16191e);
        left(series[k].date,tx+12,ty+17,tw-24,13,FG,1);
        for(int j=0;j<r.count;j++){
            int id=r.agents[j].id;
            left(agents[id].title,tx+12,ty+39+j*21,tw-110,12,agents[id].color,1);
            right(value(series[k].value[id]),tx+tw-106,ty+39+j*21,94,12,FG,0);
        }
    }
}
static void totals(double x,double y,double w,int narrow){
    const char *names[]={"Entrada sin caché","Caché leída","Caché escrita","Salida","Ahorro estimado"};
    int colors[]={0x83d3bb,0x546278,0xb59cf2,0xf6c890};
    left("Totales",x,y+10,w,16,FG,1);
    int cols=narrow?3:5;
    for(int i=0;i<5;i++){
        double xx=x+i%cols*w/cols,yy=y+40+i/cols*48;
        left(names[i],xx,yy,w/cols-6,12,MUTED,0);
        left(i<4?compact(r.parts[i]):usd(r.saved),xx,yy+21,w/cols-6,18,FG,1);
    }
    y+=narrow?141:92;
    left("Tokens por tipo",x,y,w,14,FG,1);
    double xx=x;
    rect(x,y+15,w,8,4,LINE);
    for(int i=0;i<4;i++){
        double dx=w*r.parts[i]/MAX(1.,r.tokens);
        rect(xx,y+15,dx,8,0,colors[i]);xx+=dx;
        const char *part[]={"Entrada","Lectura","Escritura","Salida"};
        double bx=x+(i%(narrow?2:4))*w/(narrow?2:4),by=y+39+(narrow?i/2*18:0);
        rect(bx,by-4,8,8,2,colors[i]);
        left(fmt("%s  %s",part[i],compact(r.parts[i])),bx+14,by,w/(narrow?2:4)-15,11,MUTED,0);
    }
}

static void table(double x,double y,double w,double h) {
    double end=x+w;int slim=w<620;
    if(w>561)left("Desglose",x,y+16,w-444,16,FG,1);
    button("Más ▾",end-66,y,66,MENU,5,strcmp(r.group,"Modelo")&&strcmp(r.group,"Día"));
    button("Día",end-118,y,48,DAY,0,!strcmp(r.group,"Día"));
    button("Modelo",end-198,y,76,MODEL,0,!strcmp(r.group,"Modelo"));
    button("Sin tarifa",end-290,y,85,UNPRICED,0,r.flags&MISSING);
    button("Exportar CSV",end-408,y,112,EXPORT,0,0);
    double head=y+60, top=y+80, rh=r.flags&COMPACT?32:45;
    double body=MAX(0.,h-80);
    double start=x+35;
    double bounds[]={start,x+w*.43,x+w*.56,x+w*.70,x+w*.85,end-10};
    const char *headers[]={!strcmp(r.group,"Modelo")?"Modelo / agente":r.group,"Tokens",slim?"%":"Proporción","Coste","Origen"};
    left("#",x+6,head,22,12,MUTED,1);
    for(int i=0;i<5;i++){
        double bx=bounds[i],bw=bounds[i+1]-bx;
        gboolean hot=hit(bx,head-16,bw,33,SORT,i+1,NULL);
        gboolean active=r.col==i+1;
        text(headers[i],bx,head,bw-18,12,active||hot?MINT:MUTED,1,i?1:-1);
        mid(active?(r.flags&ASC?"⌃":"⌄"):"↕",bx+bw-17,head,16,12,active?MINT:MUTED,0);
    }
    rect(x,top-1,w,1,0,LINE);
    ui.table=(Box){x,top,w,body};
    ui.maxscroll=MAX(0.,rh*r.rows->len-body);
    ui.scroll=CLAMP(ui.scroll,0.,ui.maxscroll);
    if(!r.rows->len)mid("Sin resultados · prueba con otro periodo o filtro",x,top+body/2,w,14,MUTED,0);
    cairo_save(ui.cr);cairo_rectangle(ui.cr,x,top,w,body);cairo_clip(ui.cr);
    for(int i=ui.scroll/rh;i<(int)r.rows->len;i++){
        double yy=top+i*rh-ui.scroll;
        if(yy>=top+body)break;
        Row *a=&g_array_index(r.rows,Row,i);
        int type=!strcmp(r.group,"Modelo")?OPEN:!strcmp(r.group,"Día")?BUCKET:!strcmp(r.group,"Sesión")?DETAILS:DRILL;
        double yy0=MAX(yy,top),height=MIN(yy+rh,top+body)-yy0;
        gboolean hot=hit(x,yy0,bounds[1]-x,height,type,type==OPEN?i:0,a->name);
        gboolean details=hit(bounds[1],yy0,end-bounds[1],height,DETAILS,i,a->name);
        if(hot||details)rect(x,yy,w-7,rh,5,0x181e20);
        double cy=yy+rh/2;
        left(fmt("%d",i+1),x+6,cy,28,12,MUTED,0);
        const Brand *b=&agents[a->id];
        image(a->id!=7?b->file:provider_file(a->provider),start,cy,20);
        const char *title=!strcmp(r.group,"Agente")?b->title:!strcmp(r.group,"Proveedor")?provider_name(a->name):a->name;
        left(title,start+28,cy-(rh==45&&*a->provider&&a->id!=7?8:0),bounds[1]-start-33,13,FG,1);
        if(rh==45&&*a->provider&&a->id!=7){
            image(provider_file(a->provider),start+28,cy+9,12);
            left(fmt("%s  ·  %s",b->title,provider_name(a->provider)),start+45,cy+9,bounds[1]-start-48,11,MUTED,0);
        }
        right(compact(a->tokens),bounds[1],cy,bounds[2]-bounds[1]-16,13,FG,0);
        double fraction=val(a)/MAX(total(),1e-12);
        double bw=bounds[3]-bounds[2]-24;
        right(percent(val(a)),bounds[2],cy-4,bw+7,12,FG,0);
        rect(bounds[2]+7,cy+7,bw,4,2,LINE);
        rect(bounds[2]+7,cy+7,MIN(bw,bw*fraction),4,2,b->color);
        right(a->rep+a->est?usd(a->cost):"—",bounds[3],cy,bounds[4]-bounds[3]-12,12,details?MINT:FG,0);
        const char *source=!(a->rep+a->est)?"Sin tarifa":a->missing?"Parcial":!a->rep?"Estimado":!a->est?"Registrado":"Mixto";
        right(source,bounds[4],cy,end-bounds[4]-13,11,a->missing?0xe2bc83:MUTED,0);
        rect(x,yy+rh-1,w-8,1,0,0x1b1e20);
    }
    cairo_restore(ui.cr);
    if(ui.maxscroll>0){
        double thumb=MAX(22.,body*body/(body+ui.maxscroll));
        rect(end-5,top,5,body,2,SURF);
        rect(end-5,top+(body-thumb)*ui.scroll/ui.maxscroll,5,thumb,2,0x535e64);
    }
}
static void render(GtkDrawingArea *area,cairo_t *cr,int width,int height,gpointer data){
    ui.cr=cr;
    ui.layout=pango_cairo_create_layout(cr);
    pango_layout_set_ellipsize(ui.layout,PANGO_ELLIPSIZE_END);
    pango_layout_set_single_paragraph_mode(ui.layout,TRUE);
    ui.font=pango_font_description_from_string("sans");
    g_array_set_size(ui.hits,0);
    double w=width-32,h=height-32;
    rect(0,0,width,height,0,BG);
    toolbar(w);
    int columns=(r.flags&COLUMNS)&&w>=945;
    double lw=columns?w*.40-10:MIN(w*.35,370);
    double legend=75+MAX(1,r.count)*42;
    double top=101;
    if(columns){
        summary(17,top,lw,legend);
        plot(17,top+legend+9,lw,h-top-legend-228);
        totals(17,h-207,lw,1);
        table(17+lw+26,top,w-lw-26,h-top-8);
    }else{
        double ph=CLAMP((h-top-310)*.52,MAX(190.,68+r.count*27.),MAX(legend,365.));
        summary(17,top,lw,ph);
        plot(17+lw+24,top,w-lw-24,ph);
        totals(17,top+ph+9,w,0);
        table(17,top+ph+167,w,h-top-ph-174);
    }
    rect(0,h,width,32,0,0x0e1011);
    rect(0,h,width,1,0,LINE);
    left(fmt("%.0f registros locales    ·    Costes en USD    ·    %.0f sin tarifa",r.known+r.missing,r.missing),17,h+16,w-120,12,MUTED,0);
    if(hit(width-133,h,130,32,SESSIONS,0,NULL))right("Ver sesiones",width-137,h+16,120,12,FG,1);
    else right(fmt("%.0f sesiones",r.sessions),width-137,h+16,120,12,MINT,r.metric==SESSIONS);
    g_object_unref(ui.layout); pango_font_description_free(ui.font);ui.cr=NULL;
}
static Hit *target(double x,double y){
    for(int i=ui.hits->len-1;i>=0;i--){
        Hit *item=&g_array_index(ui.hits,Hit,i);
        if(contains(item->box,x,y))return item;
    }
    return NULL;
}
static int sample_index(double x){
    return CLAMP((int)round((x-ui.plot.x)/MAX(ui.plot.w,1.)*((int)r.samples->len-1)),0,(int)r.samples->len-1);
}
static void motion(GtkEventControllerMotion *ctl,double x,double y,gpointer data){
    ui.mx=x;ui.my=y;
    if(ui.pressed&&(ui.dragging||contains(ui.table,ui.press_x,ui.press_y))){
        if(!ui.dragging&&fabs(y-ui.press_y)>=4)ui.dragging=TRUE;
        if(ui.dragging){
            double dy=y-ui.press_y;
            double delta=ui.press_x>ui.table.x+ui.table.w-14?dy*ui.maxscroll/MAX(1.,ui.table.h-22):-dy;
            ui.scroll=CLAMP(ui.drag_origin+delta,0.,ui.maxscroll);
            gtk_widget_set_cursor_from_name(ui.area,"grabbing");
            gtk_widget_queue_draw(ui.area);
            return;
        }
    }
    Hit *item=target(x,y);
    int index=item?(int)(item-(Hit*)ui.hits->data):-1;
    int slot=r.samples->len&&contains(ui.plot,x,y)?sample_index(x):-1;
    if(index!=ui.hover||slot!=ui.slot){
        ui.hover=index;ui.slot=slot;ui.focus=-1;
        gtk_widget_set_cursor_from_name(ui.area,item||slot>=0?"pointer":"default");
        gtk_widget_set_tooltip_text(ui.area,item?item->name:NULL);
        gtk_widget_queue_draw(ui.area);
    }
}
static void leave(GtkEventControllerMotion *ctl,gpointer data){motion(ctl,-1,-1,data);}
static gboolean wheel(GtkEventControllerScroll *ctl,double dx,double dy,gpointer data){
    ui.scroll=CLAMP(ui.scroll+dy*48.,0.,ui.maxscroll);
    gtk_widget_queue_draw(ui.area);return TRUE;
}
static void free_hit(gpointer data){
    Hit *h=data;
    g_free((gpointer)h->name);g_free(h);
}
static gboolean drop_popover(gpointer data){
    GtkWidget *pop=data;
    if(pop==ui.popover)ui.popover=NULL;
    if(gtk_widget_get_parent(pop))gtk_widget_unparent(pop);
    return G_SOURCE_REMOVE;
}
static void popover_closed(GtkPopover *pop,gpointer data){
    g_idle_add_full(G_PRIORITY_DEFAULT_IDLE,drop_popover,g_object_ref(pop),g_object_unref);
}
static void choose(GtkButton *b,gpointer data){
    Hit *h=data;
    int code=h->code,arg=h->index;
    char *value=g_strdup(h->name);
    gtk_popover_popdown(GTK_POPOVER(ui.popover));
    send(code,arg,value); g_free(value);
}
static void filter_menu(GtkEditable *entry,gpointer list){
    char *q=g_utf8_casefold(gtk_editable_get_text(entry),-1);
    for(GtkWidget *w=gtk_widget_get_first_child(list);w;w=gtk_widget_get_next_sibling(w)){
        const char *t=g_object_get_data(G_OBJECT(w),"term");
        gtk_widget_set_visible(w,!t||strstr(t,q)!=NULL);
    }
    g_free(q);
}
static void menu(Hit *h){
    if(ui.popover){gtk_widget_unparent(ui.popover);ui.popover=NULL;}
    GtkWidget *pop=ui.popover=gtk_popover_new();
    gtk_widget_set_parent(pop,ui.area);
    g_signal_connect(pop,"closed",G_CALLBACK(popover_closed),NULL);
    GdkRectangle anchor={h->box.x,h->box.y,h->box.w,h->box.h};
    gtk_popover_set_pointing_to(GTK_POPOVER(pop),&anchor);
    int k=h->index;
    GtkWidget *col=gtk_box_new(GTK_ORIENTATION_VERTICAL,4),*list=gtk_box_new(GTK_ORIENTATION_VERTICAL,1);
    int count=k<4?r.options[k]->len+1:6;
    if(count>9){
        GtkWidget *search=gtk_search_entry_new();
        gtk_box_append(GTK_BOX(col),search);
        g_signal_connect(search,"search-changed",G_CALLBACK(filter_menu),list);
    }
    GtkWidget *scroll=gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scroll),GTK_POLICY_NEVER,GTK_POLICY_AUTOMATIC);
    gtk_widget_set_size_request(scroll,CLAMP(h->box.w,226,475),MIN(count*40,355));
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scroll),list);
    gtk_box_append(GTK_BOX(col),scroll);
    for(int i=0;i<count;i++){
        const char *name=k<4?(i?g_ptr_array_index(r.options[k],i-1):all[k]):k==4?periods[i]:groups[i];
        GtkWidget *b=gtk_button_new(),*line=gtk_box_new(GTK_ORIENTATION_HORIZONTAL,9);
        gtk_widget_add_css_class(b,"flat");
        Hit *choice=g_new0(Hit,1);
        choice->code=k<4?SELECT_FILTER:k==4?(i==5?DATES:PERIOD):group_codes[i];
        choice->index=k<4?k:k==4&&i<5?days[i]:0;
        choice->name=k<4&&i?g_strdup(name):NULL;
        g_object_set_data_full(G_OBJECT(b),"option",choice,free_hit);
        g_signal_connect(b,"clicked",G_CALLBACK(choose),choice);
        if(i&&(k==1||k==2)){
            GdkPixbuf *p=icon(k==1?agents[brand(name)].file:provider_file(name),18);
            if(p){GtkWidget *img=gtk_image_new_from_pixbuf(p);gtk_image_set_pixel_size(GTK_IMAGE(img),18);gtk_box_append(GTK_BOX(line),img);}
            name=k==1?agents[brand(name)].title:provider_name(name);
        }
        GtkWidget *label=gtk_label_new(name);
        gtk_label_set_ellipsize(GTK_LABEL(label),PANGO_ELLIPSIZE_MIDDLE);
        gtk_widget_set_tooltip_text(b,name);
        gtk_box_append(GTK_BOX(line),label);
        g_object_set_data_full(G_OBJECT(b),"term",g_utf8_casefold(name,-1),g_free);
        gtk_button_set_child(GTK_BUTTON(b),line);
        gtk_box_append(GTK_BOX(list),b);
    }
    gtk_popover_set_child(GTK_POPOVER(pop),col);gtk_popover_popup(GTK_POPOVER(pop));
}
static void activate(Hit *h){
    if(h->code==MENU)menu(h);else send(h->code,h->index,h->name);
}
// Own the pointer sequence in the capture phase. GtkButton's internal gesture
// would otherwise claim the press and swallow clicks drawn on the Cairo surface.
static gboolean click(GtkEventControllerLegacy *ctl,GdkEvent *event,gpointer data){
    GdkEventType type=gdk_event_get_event_type(event);
    if(type!=GDK_BUTTON_PRESS&&type!=GDK_BUTTON_RELEASE)return FALSE;
    if(gdk_button_event_get_button(event)!=GDK_BUTTON_PRIMARY)return FALSE;
    gboolean release=type==GDK_BUTTON_RELEASE;
    if(release)ui.pressed=FALSE;
    double sx=0,sy=0;
    if(!gdk_event_get_position(event,&sx,&sy)||(ui.popover&&gtk_widget_get_visible(ui.popover))){
        if(release&&ui.dragging){ui.dragging=FALSE;gtk_widget_queue_draw(ui.area);}
        return FALSE;
    }
    GtkWidget *root=GTK_WIDGET(gtk_widget_get_root(ui.area));
    // Let dialogs, menus and native controls above the surface handle their own clicks.
    GtkWidget *picked=root?gtk_widget_pick(root,sx,sy,GTK_PICK_DEFAULT):NULL;
    graphene_point_t zero=GRAPHENE_POINT_INIT(0,0),offset=zero;
    if(root)gtk_widget_compute_point(ui.area,root,&zero,&offset);
    double x=sx-offset.x,y=sy-offset.y;
    if(picked!=ui.area||x<0||y<0||x>=gtk_widget_get_width(ui.area)||y>=gtk_widget_get_height(ui.area)){
        if(release&&ui.dragging){ui.dragging=FALSE;gtk_widget_queue_draw(ui.area);}
        return FALSE;
    }
    ui.mx=x;ui.my=y;
    if(type==GDK_BUTTON_PRESS){
        ui.pressed=TRUE;ui.dragging=FALSE;ui.press_x=x;ui.press_y=y;ui.drag_origin=ui.scroll;
        gtk_widget_grab_focus(ui.button);
        return TRUE;
    }
    if(ui.dragging){ui.dragging=FALSE;gtk_widget_queue_draw(ui.area);return TRUE;}
    Hit *h=target(x,y);
    if(h)activate(h);
    else if(contains(ui.plot,x,y)&&r.samples->len)
        send(BUCKET,0,g_array_index(r.samples,Slot,sample_index(x)).date);
    return TRUE;
}
static gboolean key(GtkEventControllerKey *ctl,guint k,guint code,GdkModifierType mods,gpointer data){
    if(ui.popover&&gtk_widget_get_visible(ui.popover))return FALSE;
    if(k==GDK_KEY_F5)send(RELOAD,0,NULL);
    else if(k==GDK_KEY_Escape)send((r.flags&BACK)?PREV:CLEAR,0,NULL);
    else if(k==GDK_KEY_Page_Down||k==GDK_KEY_Page_Up)wheel(NULL,0,(k==GDK_KEY_Page_Down?1:-1)*ui.table.h/48,NULL);
    else if(k==GDK_KEY_Right||k==GDK_KEY_Left){
        int n=ui.hits->len;if(!n)return FALSE;
        ui.focus=(ui.focus+n+(k==GDK_KEY_Right?1:-1))%n;gtk_widget_queue_draw(ui.area);
    } else if(k==GDK_KEY_Return&&ui.focus>=0&&ui.focus<(int)ui.hits->len)activate(&g_array_index(ui.hits,Hit,ui.focus));
    else return FALSE;
    return TRUE;
}
static GtkWidget *find(GtkWidget *w,const char *type){
    if(type && !strcmp(G_OBJECT_TYPE_NAME(w),type))return w;
    if(!type&&GTK_IS_BUTTON(w)&&!g_strcmp0(gtk_button_get_label(GTK_BUTTON(w)),"Panel de consumo"))return w;
    for(GtkWidget *p=gtk_widget_get_first_child(w);p;p=gtk_widget_get_next_sibling(p)){
        GtkWidget *found=find(p,type);if(found)return found;
    }
    return NULL;
}
// Keep native.run in charge of the window, event dispatch, dialogs and lifecycle.
// Replace just the stable keyed button's child with the custom drawing surface.
static gboolean attach(gpointer data){
    static int attempts;
    if(ui.area)return G_SOURCE_REMOVE;
    GList *tops=gtk_window_list_toplevels();
    GtkWidget *win=NULL;
    for(GList *t=tops;t;t=t->next){
        ui.button=find(t->data,NULL);
        if(ui.button){win=t->data;break;}
    }
    g_list_free(tops);
    if(!ui.button){
        ui.scheduled=FALSE;
        if(++attempts<120){ui.scheduled=TRUE;g_timeout_add(25,attach,NULL);}
        return G_SOURCE_REMOVE;
    }
    attempts=0;
    ui.scheduled=FALSE;
    if(ui.hits)g_array_free(ui.hits,TRUE);
    if(ui.icons)g_hash_table_destroy(ui.icons);
    ui.hits=g_array_new(FALSE,FALSE,sizeof(Hit));
    ui.icons=g_hash_table_new_full(g_str_hash,g_str_equal,g_free,g_object_unref);
    gtk_widget_add_css_class(win,"tokenbroken");
    GtkCssProvider *css=gtk_css_provider_new();
    gtk_css_provider_load_from_string(css,
      "window.tokenbroken, .tokenbroken headerbar {background:#08090a;color:#f4f5f6;box-shadow:none;}"
      ".tokenbroken headerbar {background:#0c0e10;min-height:50px;border-bottom:1px solid #25282b;}"
      ".tokenbroken .brand {font-size:20px;font-weight:700;color:#f4f5f6;}"
      ".tokenbroken .local {font-size:12px;color:#b3b9b8;background:#181b1c;border-radius:18px;padding:6px 14px;}"
      ".tokenbroken button.surface {padding:0;margin:0;border:none;box-shadow:none;outline:none;background:#08090a;}"
      ".tokenbroken popover contents {background:#171a1c;color:white;}"
      ".tokenbroken popover button:hover {background:#303537;}");
    gtk_style_context_add_provider_for_display(gtk_widget_get_display(win),GTK_STYLE_PROVIDER(css),GTK_STYLE_PROVIDER_PRIORITY_APPLICATION+10);
    g_object_unref(css);
    GtkWidget *header=find(win,"AdwHeaderBar");
    if(header){
        GtkWidget *line=gtk_box_new(GTK_ORIENTATION_HORIZONTAL,12);
        GtkWidget *logo=gtk_image_new_from_pixbuf(icon("tokenbroken.svg",32));
        gtk_image_set_pixel_size(GTK_IMAGE(logo),32);
        gtk_box_append(GTK_BOX(line),logo);
        GtkWidget *title=gtk_label_new("Tokenbroken");gtk_widget_add_css_class(title,"brand");
        gtk_box_append(GTK_BOX(line),title);
        GtkWidget *dot=gtk_label_new(NULL);gtk_label_set_markup(GTK_LABEL(dot),"<span foreground='#69deb1'>●</span>  Historial local");
        gtk_widget_add_css_class(dot,"local");
        gtk_widget_set_valign(dot,GTK_ALIGN_CENTER);
        gtk_box_append(GTK_BOX(line),dot);
        g_object_set(header,"title-widget",line,NULL);
    }
    gtk_window_set_icon_name(GTK_WINDOW(win),"app.tokenbroken.Blood");
    gtk_widget_add_css_class(ui.button,"surface");
    gtk_widget_set_halign(ui.button,GTK_ALIGN_FILL);gtk_widget_set_vexpand(ui.button,TRUE);
    ui.area=gtk_drawing_area_new();
    gtk_widget_set_size_request(ui.area,780,680);
    gtk_button_set_child(GTK_BUTTON(ui.button),ui.area);
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(ui.area),render,NULL,NULL);
    GtkEventController *m=gtk_event_controller_motion_new(),*scroll=gtk_event_controller_scroll_new(GTK_EVENT_CONTROLLER_SCROLL_VERTICAL),*keys=gtk_event_controller_key_new(),*input=gtk_event_controller_legacy_new();
    gtk_event_controller_set_propagation_phase(input,GTK_PHASE_CAPTURE);
    g_signal_connect(m,"motion",G_CALLBACK(motion),NULL);g_signal_connect(m,"leave",G_CALLBACK(leave),NULL);
    g_signal_connect(scroll,"scroll",G_CALLBACK(wheel),NULL);
    g_signal_connect(input,"event",G_CALLBACK(click),NULL);
    g_signal_connect(keys,"key-pressed",G_CALLBACK(key),NULL);
    gtk_widget_add_controller(ui.area,m);gtk_widget_add_controller(ui.area,scroll);
    // The top-level window owns the whole pointer sequence, so the release and
    // drag motion keep arriving even while GtkButton holds the implicit grab.
    gtk_widget_add_controller(win,input);
    gtk_widget_add_controller(ui.button,keys);
    return G_SOURCE_REMOVE;
}
void tb_present(void){
    if(ui.area)gtk_widget_queue_draw(ui.area);
    else if(!ui.scheduled){ui.scheduled=TRUE;g_idle_add(attach,NULL);}
}
