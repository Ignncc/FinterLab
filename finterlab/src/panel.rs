//! Compact two-pane layout in scaled GUI pixels. Register the actual painted
//! rectangles as mouse targets so resizing and text truncation never move a hit.
use mod_api::{DrawContext,SceneView};
use crate::lang::Language;
use crate::shelf::{inside,Page,Click,Kind,Panel,Range,Rect,Sample,ROOT};
use Click::*;
use crate::shortcuts::Shortcut as Key;

pub const PAPER:u32=0xffe0e0e0;
pub const MUTED:u32=0xffaaaaaa;
pub const LILAC:u32=0xffa78bfa;
pub const GREEN:u32=0xff91f481;
pub const GOLD:u32=0xffffda70;
pub const RED:u32=0xffff9999;
pub const BG:u32=0xff1e1e1e;
pub const TILE:u32=0xff333333;
pub const EDGE:u32=0xff454545;
const DARK:u32=0xff181818;
const PANEL:u32=0xff282828;
const MODE_CARD_BG:u32=0xff1c1c1c;
const MODE_CARD_EDGE:u32=0xff383838;
pub const BLUE:u32=0xff5794d0;
const HOVER:u32=0xff414a53;
const ACTIVE:u32=0xff2b4864;
const INK:u32=0xffefefef;

pub fn bar(d:&mut dyn DrawContext,[x,y,w,h]:Rect,progress:f32,tint:u32) {
    d.fill([x,y,w,h],EDGE);
    if progress>0. {d.fill([x,y,w*progress.min(1.),h],tint);}
}

struct Ui<'a> {
    d:&'a mut dyn DrawContext,
    scale:f32,
    lang:Language,
    panel:&'a Panel,
    mouse:[f32;2],
    targets:Vec<(Rect,Click)>,
}

fn camera([w,h,d]:[i32;3],step:i32,[_,_,width,height]:Rect)->SceneView {
    let (w,h,d)=(w as f32,h as f32,d as f32);
    let yaw=35.+(step as f32)*45.;
    let tilt=28.0_f32;
    let (s,c)=yaw.to_radians().sin_cos();
    let (a,b)=tilt.to_radians().sin_cos();
    let projected_w=w*c.abs()+d*s.abs();
    let projected_h=h*b+(w*s.abs()+d*c.abs())*a;
    let scale=(width/projected_w).min(height/projected_h)*0.88;
    SceneView::new([w*0.5,h*0.5,d*0.5],yaw,tilt,scale)
}

impl Ui<'_> {
    fn fill(&mut self,r:Rect,color:u32){self.d.fill(r.map(|v|v*self.scale),color);}
    fn text(&mut self,v:&str,x:f32,y:f32,tint:u32) {
        self.d.text_scaled(v,[(x*self.scale).floor(),(y*self.scale).floor()],tint,false,self.scale);
    }
    fn label(&mut self,s:&str,r:Rect,tint:u32,center:bool) {
        let [x,y,w,h]=r;
        if w<5. {return;}
        let safe=s.replace('§',"");
        let clean=crate::guide::fit(&safe,false,w,|v|self.d.text_width(v));
        let width=if center {self.d.text_width(&clean)}else{0.};
        self.text(&clean,if center{x+(w-width)/2.}else{x},y+(h-8.)/2.,tint);
    }
    fn cube(&mut self,x:f32,y:f32,r:f32) {
        let m=y+r*0.5;
        self.d.quad([[x-r,m],[x,y],[x+r,m],[x,y+r]].map(|a|a.map(|v|v*self.scale)),0xffdfcaff);
        self.d.quad([[x-r,m],[x,y+r],[x,y+r*2.],[x-r,m+r]].map(|a|a.map(|v|v*self.scale)),0xffa87bff);
        self.d.quad([[x,y+r],[x+r,m],[x+r,m+r],[x,y+r*2.]].map(|a|a.map(|v|v*self.scale)),0xff7752d8);
    }
    fn recess(&mut self,[x,y,w,h]:Rect,color:u32){
        self.fill([x,y,w,h],EDGE);
        self.fill([x+1.,y+1.,w-2.,h-2.],color);
    }
    // A non-interactive backdrop: never register a hit target for a group.
    fn mode_card(&mut self,[x,y,w,h]:Rect){
        self.fill([x,y,w,h],MODE_CARD_EDGE);
        self.fill([x+1.,y+1.,w-2.,h-2.],MODE_CARD_BG);
    }
    fn glyph(&mut self,x:f32,y:f32,rows:[u8;5],color:u32){
        for (row,bits) in rows.into_iter().enumerate(){
            for col in 0..5 {if bits&(1<<col)!=0 {self.fill([x+col as f32,y+row as f32,1.,1.],color);}}
        }
    }
    fn button(&mut self,r:Rect,name:&str,cmd:Click,color:u32) {
        let active=!self.panel.blocked(cmd);
        let hover=active && inside(r,self.mouse);
        let [x,y,w,h]=r;
        let icon=match name {
            "<"=>Some([8,4,2,4,8]),">"=>Some([2,4,8,4,2]),"×"=>Some([17,10,4,10,17]),
            "-"=>Some([0,0,31,0,0]),"+"=>Some([4,4,31,4,4]),_=>None,
        };
        let selected=color==ACTIVE || color==BLUE;
        self.fill(r,if !active {PANEL}else if hover || selected {BLUE}else{EDGE});
        self.fill([x+1.,y+1.,w-2.,h-2.],if !active {BG}else if hover {HOVER}
            else if selected {ACTIVE}else{color});
        if let Some(rows)=icon {
            self.glyph((x+w/2.-2.).floor(),(y+h/2.-2.).floor(),rows,PAPER);
        }else if !name.is_empty(){
            self.label(name,[x+3.,y,w-6.,h],if active{INK}else{MUTED},true);
        }
        self.targets.push((r,cmd));
    }
    fn switch(&mut self,[x,y,w,h]:Rect,label:&str,on:bool,cmd:Click){
        self.button([x,y,w,h],"",cmd,PANEL);
        let enabled=!self.panel.blocked(cmd);
        self.label(label,[x+5.,y,w-34.,h],if enabled {PAPER}else{MUTED},false);
        let top=y+(h-10.)/2.;
        self.fill([x+w-25.,top,20.,10.],if !enabled {BG}else if on {BLUE}else{EDGE});
        self.fill([x+w-if on {14.}else{24.},top+1.,8.,8.],if enabled{INK}else{MUTED});
    }
    fn slider(&mut self,[x,y,w,h]:Rect,range:Range){
        let (min,max,step)=range.limits();
        let value=self.panel.sliding.filter(|v|v.0==range).map_or_else(||range.value(self.panel),|v|v.2);
        let r=[x+17.,y,w-34.,h];
        self.recess(r,if inside(r,self.mouse){HOVER}else{DARK});
        let t=(value-min) as f32/(max-min) as f32;
        if t>0. {self.fill([r[0]+1.,y+h-3.,(r[2]-2.)*t,2.],BLUE);}
        self.value(r,range,value);
        self.targets.push((r,Slider(range)));
        self.button([x,y,16.,h],"-",range.adjust(-step),TILE);
        self.button([x+w-16.,y,16.,h],"+",range.adjust(step),TILE);
    }
    fn numeric(&mut self,r:Rect,range:Range){
        let value=self.panel.sliding.filter(|v|v.0==range).map_or_else(||range.value(self.panel),|v|v.2);
        self.recess(r,if inside(r,self.mouse){HOVER}else{DARK});
        self.value(r,range,value);
        self.targets.push((r,Slider(range)));
    }
    fn value(&mut self,r:Rect,range:Range,value:i32){
        let text=if let Some((_,input))=self.panel.number.as_ref().filter(|(k,_)|*k==range){
            self.fill(r,ACTIVE);
            format!("{input}_")
        }else{range.format(value)};
        let [x,y,w,h]=r;
        let width=self.d.text_width(&text);
        let size=((w-4.)/width.max(1.)).min(1.);
        let pos=[x+(w-width*size)/2.,y+(h-8.*size)/2.];
        self.d.text_scaled(&text,pos.map(|p|p*self.scale),PAPER,false,size*self.scale);
    }
    fn key_button(&mut self,p:&Panel,key:Key,r:Rect){
        let waiting=p.capture==Some(key);
        let text=if waiting {"...".into()}else{p.shortcut(key)};
        self.button(r,&text,Capture(key),if waiting{BLUE}else{ACTIVE});
    }
    fn field(&mut self,r:Rect,value:&str,hint:&str,cmd:Click,focus:Option<Click>){
        let [x,y,w,h]=r;
        let typing=focus==Some(cmd);
        self.fill(r,if typing {BLUE}else{EDGE});
        self.fill([x+1.,y+1.,w-2.,h-2.],DARK);
        let mut v=if value.is_empty() && !typing {hint.into()}else{value.to_owned()};
        if typing {
            v.push('_');
            while v.len()>1 && self.d.text_width(&v)>w-10. {
                let n=v.chars().next().unwrap().len_utf8();v.drain(..n);
            }
        }
        self.label(&v,[x+5.,y,w-10.,h],if value.is_empty(){MUTED}else{PAPER},false);
        self.targets.push((r,cmd));
    }
    fn sample(&mut self,r:Rect,file:&Sample,angle:i32){
        let [x,y,w,h]=r;
        self.label(&file.name,[x+4.,y,w-8.,16.],PAPER,true);
        let area=[x,y+17.,w,h-35.];
        self.recess(area,TILE);
        let [ax,ay,aw,ah]=area;
        let mut dx=12.;
        while dx<aw {self.fill([ax+dx,ay,1.,ah],0x14ffffff);dx+=12.;}
        let mut dy=12.;
        while dy<ah {self.fill([ax,ay+dy,aw,1.],0x14ffffff);dy+=12.;}
        let model=[ax+16.,ay+1.,aw-32.,ah-2.];
        let clip=&file.clip;
        // Unlike fill and hit testing, draw_scene accepts opposite corners.
        let bounds=[model[0],model[1],model[0]+model[2],model[1]+model[3]];
        let bounds=bounds.map(|v|v*self.scale);
        let mut view=camera(file.thumbnail.span,angle,model);
        view.scale*=self.scale;
        if !file.thumbnail.draw(self.d,bounds,view) {
            self.label(self.lang.text("Vista incompleta","Preview incomplete"),model,GOLD,true);
        }else if file.thumbnail.reduced {
            self.label(self.lang.text("Vista simplificada","Simplified preview"),[ax,ay+ah-14.,aw,12.],PAPER,true);
        }
        self.targets.push((model,Model));
        self.button([ax+1.,ay+(ah-18.)/2.,14.,18.],"<",View(-1),TILE);
        self.button([ax+aw-15.,ay+(ah-18.)/2.,14.,18.],">",View(1),TILE);
        let [a,b,c]=clip.span;
        let count=if w<155. {format!("{} bl.",clip.count)}else{format!("{} {}",clip.count,self.lang.text("bloques","blocks"))};
        if !clip.actors.is_empty() || clip.omitted>0 {
            self.label(&format!("{} ent. · {} {}",clip.actors.len(),clip.omitted,self.lang.text("omitidas","skipped")),[ax,ay+2.,aw,12.],PAPER,true);
        }
        self.label(&format!("{a}×{b}×{c}  ·  {count}"),[x,y+h-17.,w,17.],PAPER,true);
    }
    fn placeholder(&mut self,[x,y,w,h]:Rect,headline:&str,hint:&str) {
        self.fill([x,y,w,h],TILE);
        let mid=y+h/2.;
        self.cube(x+w/2.,mid-25.,10.);
        self.label(headline,[x+2.,mid,w-4.,14.],PAPER,true);
        self.label(hint,[x+2.,mid+14.,w-4.,14.],MUTED,true);
    }
    fn materials(&mut self,p:&Panel,[x,y,w,h]:Rect,
                 icon:&mut impl FnMut(&str,&mut dyn DrawContext,[f32;2],f32)->bool)->usize {
        use crate::supplies::{Filter,Order};
        const ROW:f32=32.;
        let (supplies,_)=p.material_rows();
        let tr=|es,en|p.lang.text(es,en);
        let extra=if p.mat_query.is_empty(){0.}else{17.};
        self.field([x,y,w-182.-extra,17.],&p.mat_query,tr("Buscar...","Search..."),MatSearch,p.focus);
        if extra>0. {self.button([x+w-199.,y,16.,17.],"×",MatReset,TILE);}
        let filter=match p.mat_filter {
            Filter::All=>tr("Todos","All"),Filter::Missing=>tr("Faltantes","Missing"),
            Filter::Pending=>tr("Pendientes","Pending"),Filter::Enough=>tr("Suficientes","Enough"),Filter::Complete=>tr("Completos","Complete"),
        };
        let order=match p.mat_sort {
            Order::Pending=>tr("Pendiente","Pending"),Order::Reverse=>"Z–A",Order::Missing=>tr("Falta","Missing"),Order::Name=>"A–Z",Order::Total=>"Total",
        };
        self.button([x+w-179.,y,88.,17.],filter,MatFilter,if p.mat_filter==Filter::All{TILE}else{ACTIVE});
        self.button([x+w-88.,y,88.,17.],order,MatSort,TILE);
        let (y,h)=(y+20.,h-20.);
        let rows=(((h-40.)/ROW).floor() as usize).max(1);
        let total=p.material_count();
        let offset=p.mat_offset.min(total.saturating_sub(1));
        let stack_width=100.;
        let step=(w-26.-stack_width)/4.;
        let column=|i:usize|if i==4 {(x+w-stack_width,stack_width)}else{(x+26.+i as f32*step,step)};
        self.fill([x,y,w,16.],ACTIVE);
        for (i,title) in ["Total",tr("Pend.","Pending"),tr("Llevas","Have"),tr("Falta","Missing"),tr("Stacks + sueltos","Stacks + loose")].into_iter().enumerate(){
            let (left,width)=column(i);
            self.label(title,[left,y,width,16.],if i>=3 {GOLD}else{PAPER},true);
        }
        let mut detail=None;
        for (i,j) in (offset..total).take(rows).enumerate() {
            let m=&supplies[p.mat_indices.as_ref().map_or(j,|v|v[j])];
            let top=y+18.+i as f32*ROW;
            let (tint,status)=if m.pending()==0 {(BLUE,tr("Completo","Complete"))}
                else if p.icons.manual(&m.id) {(MUTED,tr("Sin objeto","No item"))}
                else if m.need==0 {(GREEN,tr("Corregir","Adjust"))}
                else {match m.missing() {
                    Some(0)=>(GREEN,tr("Suficiente","Enough")),
                    Some(_) if m.have==Some(0)=>(RED,""),
                    Some(_)=>(GOLD,tr("Parcial","Partial")),
                    None=>(MUTED,"–"),
                }};
            self.fill([x,top,w,ROW-1.],if i%2==0 {TILE}else{0xff353535});
            self.fill([x,top,2.,ROW-1.],tint);
            let slot=[x+4.,top+5.,19.,19.];
            self.recess(slot,PANEL);
            // Native inventory model, including non-block ingredients.
            if !icon(&m.id,self.d,[(slot[0]+1.)*self.scale,(slot[1]+1.)*self.scale],17.*self.scale) {
                self.cube(slot[0]+9.,slot[1]+4.,5.);
            }
            let title=p.icons.name(&m.id);
            self.label(title,[x+28.,top,w-106.,14.],PAPER,false);
            self.label(status,[x+w-76.,top,74.,14.],tint,true);
            let values=[Some(m.total),Some(m.pending()),m.have,m.missing(),m.missing()];
            for (col,n) in values.into_iter().enumerate() {
                let text=if col==4 {p.quantity(&m.id,n)}else{n.map_or_else(||"–".into(),|v|v.to_string())};
                let (left,step)=column(col);
                let color=if col>=3 {tint}else{PAPER};
                let width=self.d.text_width(&text);
                if width>step-2. {
                    let scale=(step-2.)/width;
                    self.d.text_scaled(&text,[left+1.,top+20.-scale*4.].map(|v|v*self.scale),color,false,scale*self.scale);
                }else {
                    self.label(&text,[left,top+13.,step,14.],color,true);
                }
            }
            self.fill([x+27.,top+28.,w-30.,2.],DARK);
            if m.placed>0 {self.fill([x+27.,top+28.,(w-30.)*m.placed as f32/m.total as f32,2.],tint);}
            if inside([x,top,w,ROW],self.mouse) {
                let size=p.icons.limit(&m.id).map_or_else(||"–".into(),|n|n.to_string());
                detail=Some(format!("{title} · Stack: {size} · {}: {}",tr("Colocado","Placed"),m.placed));
            }
        }
        if total==0 {
            let text=if supplies.is_empty() {tr("Sin materiales adicionales","No additional materials")}
                else if p.mat_filter==Filter::Missing && p.bag.is_none() {tr("Inventario no disponible","Inventory unavailable")}
                else {tr("Sin coincidencias","No matches")};
            self.label(text,[x,y+18.,w,h-40.],MUTED,true);
        }
        let by=y+h-17.;
        if offset>0 {self.button([x,by,24.,17.],"<",MatPrev,TILE);}
        if offset+rows<total{self.button([x+w-24.,by,24.,17.],">",MatNext,TILE);}
        let end=(offset+rows).min(total);
        let start=(offset+1).min(end);
        let page=detail.unwrap_or_else(||format!("{start}–{end} {} {total}",tr("de","of")));
        self.label(&page,[x+24.,by,w-48.,17.],MUTED,true);
        rows
    }
    fn listing(&mut self,p:&Panel,[x,y,w,h]:Rect)->(usize,usize) {
        let matches=p.matches();
        let tr=|es,en|p.lang.text(es,en);
        let rows=(((h-59.)/20.).floor() as usize).max(1);
        let pages=matches.len().div_ceil(rows).max(1);
        let offset=(p.offset/rows).min(pages-1)*rows;
        let extra=if p.query.is_empty(){0.}else{19.};
        self.field([x,y,w-extra,17.],&p.query,tr("Buscar plano...","Find plan..."),Search,p.focus);
        if extra>0. {self.button([x+w-17.,y,17.,17.],"×",Reset,TILE);}
        let step=((w-4.)/3.).floor();
        for (i,(caption,kind)) in [(tr("Todos","All"),None),("Schem",Some(Kind::Schem)),("Lite",Some(Kind::Lite))].into_iter().enumerate(){
            self.button([x+i as f32*(step+2.),y+20.,step,15.],caption,Filter(kind),
                if p.filter==kind {ACTIVE}else{TILE});
        }
        if matches.is_empty() {
            if p.entries.is_empty() {
                self.placeholder([x,y+38.,w,h-58.],tr("Carpeta vacía","Empty folder"),
                    tr("Usa Importar y luego Actualizar","Use Import, then Refresh"));
            }else {self.label(tr("Sin resultados","No results"),[x,y+38.,w,h-58.],MUTED,true);}
        }
        for (row,&index) in matches.iter().skip(offset).take(rows).enumerate() {
            let item=&p.entries[index];
            let top=y+39.+row as f32*20.;
            let r=[x,top,w,18.];
            let selected=p.selected.as_ref().is_some_and(|v|v.name==item.name);
            let hover=inside(r,self.mouse);
            self.fill(r,if hover {HOVER}else if selected {ACTIVE}else{0xff333333});
            let (glyph,tint)=match item.kind {
                Kind::Folder=>([3,31,17,17,31],GOLD),Kind::Schem=>([31,17,21,17,31],PAPER),Kind::Lite=>([4,14,21,14,4],GREEN),
            };
            self.fill([x,top,2.,18.],tint);
            self.glyph(x+6.,top+6.,glyph,tint);
            let large=item.bytes>crate::format::FILE_MAX as u64;
            let detail=if item.kind==Kind::Folder {String::new()} else if large {"!".into()}
                else if let Some(Some((count,_)))=p.counts.get(index) {count.to_string()}
                else if w>186. || matches!(p.order,crate::shelf::Order::Largest|crate::shelf::Order::Smallest) {
                    format!("{} K",item.bytes.div_ceil(1024))
                }else{String::new()};
            let tag=if detail.is_empty(){0.}else{self.d.text_width(&detail)+6.};
            let active=p.live.is_some() && p.current.as_ref().is_some_and(|v|v.name==crate::shelf::relative(&p.folder,&item.name));
            if active {self.fill([x+2.,top,3.,18.],GREEN);}
            self.label(&item.name,[x+17.,top,w-21.-tag,18.],if active {GREEN}else if large {GOLD}else{PAPER},false);
            if tag>0. {self.text(&detail,x+w-tag,top+5.,if large{GOLD}else{MUTED});}
            self.targets.push((r,Select(index)));
        }
        let bottom=y+h-17.;
        if offset>0 {self.button([x,bottom,21.,17.],"<",Prev,TILE);}
        if offset+rows<matches.len(){self.button([x+w-21.,bottom,21.,17.],">",Next,TILE);}
        self.label(&format!("{} / {pages}  ·  {}",offset/rows+1,matches.len()),
                   [x+22.,bottom,w-44.,17.],MUTED,true);
        (rows,offset)
    }
}

pub fn paint(d:&mut dyn DrawContext,mouse:[f32;2],p:&Panel,
             mut icon:impl FnMut(&str,&mut dyn DrawContext,[f32;2],f32)->bool)->(Vec<(Rect,Click)>,usize,usize) {
    let scale=(p.prefs.menu as f32/100.).min(d.size()[0]/456.).min(d.size()[1]/268.);
    if !scale.is_finite() || scale<=0. {return (vec![],1,0);}
    let [sw,sh]=d.size().map(|v|(v/scale).round());
    let mouse=mouse.map(|v|v/scale);
    let tr=|es,en|p.lang.text(es,en);
    let mut u=Ui{d,scale,mouse,lang:p.lang,panel:p,targets:Vec::with_capacity(32)};
    let screen=u.d.size();
    u.d.fill([0.,0.,screen[0],screen[1]],0x80000000);
    let full=(sw-12.).min(600.);
    let h=(sh-12.).min(352.);
    let start=((sw-full)/2.).floor();
    let y=((sh-h)/2.).floor();
    let nav=if p.prefs.icons {27.}else{106.};
    let side=if p.prefs.right {start+full-nav}else{start};
    let x=if p.prefs.right {start}else{start+nav};
    let w=full-nav;
    let right=x+w;
    u.fill([start-2.,y-2.,full+4.,h+4.],DARK);
    u.fill([start-1.,y-1.,full+2.,h+2.],EDGE);
    u.fill([start,y,full,h],BG);
    u.recess([x+2.,y+26.,w-5.,h-29.],PANEL);
    u.cube(side+14.,y+7.,7.);
    if !p.prefs.icons {u.text("FinterLab",side+27.,y+10.,LILAC);}
    u.label(p.page.label(p.lang),[x+9.,y+4.,w-130.,19.],INK,false);
    u.label(if p.survival {tr("Supervivencia","Survival")}else{tr("Creativo","Creative")},[right-118.,y+4.,88.,19.],INK,true);
    u.button([right-23.,y+4.,19.,19.],"×",Close,TILE);
    let step=((h-49.)/8.).floor().min(24.);
    for (row,id) in p.prefs.order.into_iter().enumerate() {
        let i=id as usize;
        let page=Page::NAV[i];
        let top=y+30.+row as f32*step;
        let selected=page==p.page || page==Page::Guide && matches!(p.page,Page::Rendering|Page::Outline);
        let r=[side+3.,top,nav-6.,step-2.];
        u.button(r,"",Tab(page),if selected{ACTIVE}else{TILE});
        let tint=if selected{INK}else{PAPER};
        if !p.prefs.icons {u.label(page.label(p.lang),[side+20.,top,nav-24.,step-2.],tint,false);}
        let at=[side+7.,top+(step-14.)/2.].map(|v|v*scale);
        if p.nav_icons[i].as_ref().is_some_and(|stack|u.d.item_stack(stack,at,12.*scale)){continue;}
        // Keep the navigation usable if the pack cannot draw an item.
        let glyph=[ [14,10,31,17,31],[12,31,17,17,31],[4,14,31,14,4],[31,14,4,4,4],
                    [31,21,31,21,31],[31,17,31,4,14],[31,17,21,17,31],[10,31,14,31,10] ][i];
        u.glyph(side+10.,top+step/2.-3.,glyph,tint);
    }
    if !p.prefs.icons {u.label(env!("CARGO_PKG_VERSION"),[side+3.,y+h-19.,nav-6.,18.],MUTED,true);}
    let mut rows=p.rows;
    let mut offset=p.offset;
    let left=x+9.;
    let top=y+56.;
    let body=h-79.;
    let lw=((w-26.)*0.5).floor();
    let rx=left+lw+8.;
    let rw=right-9.-rx;
    let bottom=top+body;
    let hint;
    if p.page==Page::Controls {
        u.field([left,top-24.,w-137.,19.],&p.key_query,tr("Buscar acción o tecla","Search actions or keys"),KeySearch,p.focus);
        u.button([right-124.,top-24.,115.,19.],tr("Restaurar todo","Reset all"),ResetKeys,TILE);
        let count=p.key_list().count();
        rows=((body-21.)/20.).floor() as usize;
        let first=p.key_offset.min(count.saturating_sub(rows));
        let groups=["General",tr("Supervivencia","Survival"),tr("Creativo","Creative")];
        // At most eleven actions. Group the visible slice so a header and
        // backdrop are repeated even when scrolling starts inside a mode.
        let visible:Vec<_>=p.key_list().skip(first).take(rows).collect();
        let mut i=0;
        for group in visible.chunk_by(|a,b|a.group()==b.group()) {
            let row=top+i as f32*20.;
            u.mode_card([left-3.,row-1.,w-12.,group.len() as f32*20.-1.]);
            u.label(groups[group[0].group()],[left,row,79.,18.],BLUE,false);
            for &key in group {
                let row=top+i as f32*20.;
                let conflict=p.bindings.as_ref().and_then(|b|b.warning_for_action(key,p.lang)).is_some();
                u.label(key.title(p.lang),[left+80.,row,w-229.,18.],if conflict {GOLD}else{PAPER},false);
                u.key_button(p,key,[right-137.,row,85.,18.]);
                u.button([right-50.,row,19.,18.],"×",Assign(key,false),TILE);
                u.button([right-29.,row,20.,18.],"↺",Assign(key,true),TILE);
                i+=1;
            }
        }
        u.label(&format!("{} / {}",count,crate::shortcuts::COUNT),[left,bottom-19.,lw,18.],MUTED,false);
        u.button([right-52.,bottom-19.,20.,18.],"<",Scroll(-(rows as i32)),TILE);
        u.button([right-30.,bottom-19.,20.,18.],">",Scroll(rows as i32),TILE);
        hint=tr("Pulsa una combinación. Esc cancela. /flab abre el menú.","Press a combination. Esc cancels. /flab opens the menu.").into();
    } else if p.page==Page::Settings {
        use crate::interface::Edit;
        let lang=match p.prefs.locale {1=>"Español",2=>"English",_=>"Horizon"};
        let v=p.prefs;
        let step=(body/8.).floor().min(30.);
        let bh=step-2.;
        u.label("General",[left,top-23.,lw,19.],BLUE,false);
        u.label(tr("Orden de pestañas","Tab order"),[rx,top-23.,rw,19.],BLUE,false);
        u.button([left,top,lw,bh],&format!("{}: {lang}",tr("Idioma","Language")),Preference(Edit::Language),TILE);
        for (i,(label,on,action)) in [
            (tr("Avisos y pistas","Notices and tips"),v.notices,Edit::Notices),
            (tr("Barra a la derecha","Right sidebar"),v.right,Edit::Side),
            (tr("Solo iconos","Icons only"),v.icons,Edit::Icons),
            (tr("Recordar última","Remember last"),v.remember,Edit::Remember)
        ].into_iter().enumerate() {
            u.switch([left,top+step*(i+1) as f32,lw,bh],label,on,Preference(action));
        }
        u.button([left,top+5.*step,lw,bh],&format!("{}: {}",tr("Inicio","Start"),Page::NAV[v.first as usize].label(p.lang)),Preference(Edit::First),TILE);
        u.label(tr("Menú","Menu"),[left,top+6.*step,36.,bh],PAPER,false);
        u.slider([left+37.,top+6.*step,lw-37.,bh],Range::Menu);
        u.button([left,top+7.*step,lw,bh],tr("Restaurar ajustes","Reset settings"),Preference(Edit::ResetGeneral),TILE);
        for (i,id) in v.order.into_iter().enumerate(){
            let row=top+i as f32*step;
            u.label(Page::NAV[id as usize].label(p.lang),[rx,row,rw-45.,bh],PAPER,false);
            if i>0 {u.button([rx+rw-42.,row,20.,bh],"↑",Preference(Edit::Shift(i,-1)),TILE);}
            if i<7 {u.button([rx+rw-20.,row,20.,bh],"↓",Preference(Edit::Shift(i,1)),TILE);}
        }
        hint=tr("Idioma, avisos y escala del menú.","Language, notices and menu scale.").into();
    } else if p.page==Page::Hud {
        use crate::interface::Edit;
        let v=p.prefs;
        let step=(body/7.).floor().min(32.);
        let bh=step-3.;
        u.label(tr("Vista previa · Arrastra para mover","Preview · Drag to move"),[left,y+31.,w-18.,19.],PAPER,false);
        for (i,(text,edit)) in [
            (if v.enabled {tr("HUD activado","HUD enabled")}else{tr("HUD desactivado","HUD disabled")},Edit::Toggle),
            (if v.compact {tr("Compacto","Compact")}else{tr("Detallado","Detailed")},Edit::Compact),
            (v.name(p.lang),Edit::Corner),
        ].into_iter().enumerate(){
            u.button([left,top+i as f32*step,lw,bh],text,Preference(edit),if i==0 && v.enabled{ACTIVE}else{TILE});
        }
        for (i,(title,range)) in [("HUD",Range::Hud),(tr("Menú","Menu"),Range::Menu),(tr("Fondo","Alpha"),Range::Alpha)].into_iter().enumerate(){
            let row=top+(i+3) as f32*step;
            u.label(title,[left,row,36.,bh],PAPER,false);
            u.slider([left+37.,row,lw-37.,bh],range);
        }
        u.button([left,top+6.*step,lw,bh],tr("Restaurar HUD","Reset HUD"),Preference(Edit::ResetHud),TILE);
        let area=[rx,top,rw,step*3.-3.];
        u.recess(area,BG);
        for (i,name) in [tr("Tamaño","Size"),tr("Giro","Turn"),tr("Capas","Layers"),tr("Cantidad","Count"),
            tr("Progreso","Progress"),tr("Atajos","Keys"),tr("Avisos","Notices")].into_iter().enumerate(){
            let width=(rw-2.)/2.;
            u.switch([rx+(i%2) as f32*(width+2.),top+(3+i/2) as f32*step,width,bh],name,v.show[i],Preference(Edit::Field(i)));
        }
        let factor=v.hud as f32/100.;
        let preview=v.bounds(area,[rw*0.62*factor,if v.compact{19.}else{32.}*factor]);
        let [a,b,c,h]=preview;
        u.fill(preview,v.background());
        u.fill([a,b,2.,h],LILAC);
        let ratio=p.stats.map_or(0.65,|s|s.done as f32/s.total.max(1) as f32);
        let text=format!("{}{}",if v.show[2]{"Y 64"}else{""},
            if v.show[4]{format!(" {:.0}%",ratio*100.)}else{String::new()});
        u.label(&text,[a+3.,b,c-4.,h*0.65],PAPER,true);
        if v.show[5] && !v.compact && h>=30. {u.label(&p.shortcut(Key::Menu),[a+3.,b+h*0.55,c-4.,10.],MUTED,true);}
        if v.show[4]{bar(u.d,[a+3.,b+h-4.,c-6.,2.].map(|v|v*scale),ratio,BLUE);}
        u.targets.extend([(area,DragArea),(preview,DragHud)]);
        hint=tr("Ejemplo · Escala del HUD y del menú independientes.","Example · HUD and menu scale independently.").into();
    } else if p.page==Page::Building && p.survival && p.confirm.is_none() {
        u.mode_card([left-3.,y+30.,w-12.,bottom-y-29.]);
        u.label(tr("Supervivencia · Smart","Survival · Smart"),[left,y+33.,w-112.,17.],PAPER,false);
        u.button([right-92.,y+33.,83.,17.],tr("Volver","Back"),Tab(Page::Project),TILE);
        u.switch([left,top,w-18.,20.],"Smart Placement",p.smart,ToggleSmart);
        let key=p.shortcut(Key::Smart);
        u.label(if p.smart_slot==0 {tr("Solo barra","Hotbar only")}else{tr("Smart Inventory · Ranura","Smart Inventory · Slot")},[left,top+24.,w-126.,20.],PAPER,false);
        u.slider([right-111.,top+24.,102.,20.],Range::Slot);
        for (i,(label,on,action)) in [
            (tr("Orientación automática","Auto orientation"),p.auto,ToggleOrientation),
            (tr("Sin orientación","If unsupported"),p.strict,ToggleStrict),
            (tr("Ayuda visual","Visual guidance"),p.visual,ToggleVisual),
        ].into_iter().enumerate() {
            let row=top+48.+(if body<116. {22.}else{24.})*i as f32;
            if action!=ToggleStrict {u.switch([left,row,w-18.,20.],label,on,action);continue;}
            u.label(label,[left,row,w-126.,20.],PAPER,false);
            let value=if on {tr("Estricta","Strict")}else{tr("Permisiva","Permissive")};
            u.button([right-111.,row,102.,20.],value,
                action,if on {ACTIVE}else{TILE});
        }
        if p.progress.is_some() {
            u.label(&p.guidance,[left,top+119.,w-18.,17.],GOLD,false);
            u.button([left,bottom-22.,lw,20.],tr("Materiales","Materials"),Tab(Page::Materials),TILE);
            u.button([rx,bottom-22.,rw/2.-1.,20.],tr("Anterior","Prev error"),Navigate(-1),TILE);
            u.button([rx+rw/2.+1.,bottom-22.,rw/2.-1.,20.],tr("Siguiente","Next error"),Navigate(1),TILE);
        }
        hint=format!("{key} · {}",tr("Manual: solo barra. 1–9: reposición automática.","Manual: hotbar only. 1–9: automatic refill."));
    } else if p.page==Page::Building && p.confirm.is_none() {
        u.mode_card([left-3.,y+30.,w-12.,bottom-y-29.]);
        u.label(tr("Creativo · Servidor local","Creative · Local server"),[left,y+32.,w-18.,18.],PAPER,false);
        if p.busy {
            u.button([left,top,w-18.,22.],tr("Cancelar operación","Cancel operation"),StopBuild,BLUE);
        }else {
            u.button([left,top,lw,22.],tr("Deshacer","Undo"),Undo,TILE);
            u.button([rx,top,rw,22.],tr("Rehacer","Redo"),Redo,TILE);
            if p.live.is_some() {
                u.button([left,top+28.,lw,22.],tr("Comprobar","Check"),Check,TILE);
                u.button([rx,top+28.,rw,22.],tr("Colocar...","Place..."),Place,BLUE);
                u.button([left,top+56.,w-18.,22.],if p.overlay {tr("Superponer · Sí","Overlay · On")}else{tr("Superponer · No","Overlay · Off")},Overlay,if p.overlay{ACTIVE}else{TILE});
            }else {u.button([left,top+28.,w-18.,22.],tr("Elegir plano","Choose plan"),Tab(Page::Builds),TILE);}
        }
        hint=tr("El servidor comprueba permisos y confirma los cambios.","Server checks permissions and confirms edits.").into();
    } else if p.page==Page::Outline {
        use crate::outline::Change as C;
        let v=p.rendering.outline;
        let step=(body/6.).floor().min(32.);
        let bh=step-3.;
        let key=p.shortcut(Key::Outline);
        u.label(&format!("Smart Outline · {key}"),[left,y+33.,w-110.,17.],PAPER,false);
        u.button([right-92.,y+33.,83.,17.],tr("Volver","Back"),Tab(Page::Guide),TILE);
        let mode=v.mode(p.survival).label(p.lang);
        let context=if p.survival {tr("Supervivencia","Survival")}else{tr("Creativo","Creative")};
        u.mode_card([left-3.,top-2.,lw+6.,bh+4.]);
        u.button([left,top,lw,bh],&format!("{context} · {mode}"),Outline(C::Cycle),BLUE);
        for (i,label) in [tr("Pendiente","Pending"),tr("Orientación","Orientation"),tr("Material","Material")].into_iter().enumerate() {
            let row=top+step*(1+i) as f32;
            let color=v.colors[i];
            u.button([left,row,lw,bh],"",Pick(i),if p.picker==Some(i){ACTIVE}else{TILE});
            u.fill([left+5.,row+(bh-8.)/2.,8.,8.],color|0xff000000);
            u.label(label,[left+17.,row,lw-66.,bh],PAPER,false);
            u.label(&format!("#{color:06X}"),[left+lw-46.,row,44.,bh],MUTED,false);
        }
        for (i,(name,range)) in [
            (tr("Grosor","Width"),Range::Width),
            (tr("Opacidad","Opacity"),Range::Opacity),
        ].into_iter().enumerate(){
            let row=top+step*(4+i) as f32;
            u.label(name,[left,row,50.,bh],PAPER,false);
            u.slider([left+51.,row,lw-51.,bh],range);
        }
        if let Some(i)=p.picker {
            u.button([rx,top,rw,bh],tr("Listo","Done"),Pick(i),ACTIVE);
            for (k,label) in ["R","G","B","#"].into_iter().enumerate(){
                let row=top+(k+1) as f32*step;
                let range=if k<3 {Range::Channel(i,k)}else{Range::Hex(i)};
                u.label(label,[rx,row,14.,bh],PAPER,true);
                u.numeric([rx+16.,row,rw-16.,bh],range);
            }
            u.button([rx,top+5.*step,rw,bh],tr("Siguiente color","Next swatch"),Outline(C::Color(i)),TILE);
        }else{
        for (i,(name,on,action)) in [
            (tr("A través de bloques","Through blocks"),v.through,C::Through),

            (tr("Resaltar objetivo","Highlight target"),v.focus,C::Focus),
            (tr("Avance automático","Auto-advance"),v.advance,C::Advance),
        ].into_iter().enumerate(){
            let row=top+step*i as f32;
            u.switch([rx,row,rw,bh],name,on,Outline(action));
        }
        if p.survival {
            let filter=if v.errors {tr("Incorrectos","Incorrect")}else if v.missing {tr("Faltantes","Missing")}else{tr("Ambos","Both")};
            u.button([rx,top+3.*step,rw,bh],&format!("{}: {filter}",tr("Mostrar","Show")),Outline(C::Errors),ACTIVE);
        }
        u.button([rx,top+5.*step,rw,bh],tr("Restaurar valores","Reset defaults"),Outline(C::Reset),DARK);
        u.switch([rx,top+4.*step,rw,bh],"Outline",v.mode(p.survival).outlines(),Outline(C::Lines));
        }
        hint=tr("Pulsa un color para editar RGB o #RRGGBB.","Click a color to edit RGB or #RRGGBB.").into();
    } else if p.page==Page::Rendering {
        let v=p.rendering;
        let toggle=|on|if on {tr("Activado","On")}else{tr("Desactivado","Off")};
        let step=(body/if v.solid {4.}else{5.}).floor().min(26.);
        u.label(tr("Render 3D","Rendering"),[left,y+33.,w-200.,17.],PAPER,false);
        u.button([right-184.,y+33.,88.,17.],"Smart Outline",Tab(Page::Outline),ACTIVE);
        u.button([right-92.,y+33.,83.,17.],tr("Volver","Back"),Tab(Page::Guide),TILE);
        for (i,(label,value,action)) in [
            (tr("Modo","Render mode"),if v.solid {tr("Sólido","Solid")}else{tr("Transparente","Transparent")},RenderMode),
            (tr("Ocultar caras internas","Face culling"),toggle(v.faces),Faces),
            (tr("Recorte por cámara","Frustum culling"),toggle(v.frustum),Frustum),
        ].into_iter().enumerate(){
            let row=top+step*i as f32;
            u.label(label,[left,row,w-126.,step-4.],PAPER,false);
            u.button([right-111.,row,102.,step-4.],value,action,if i==0 {BLUE}else{TILE});
        }
        for (i,(label,range)) in [
            (tr("Tamaño del gizmo","Gizmo size"),Range::Gizmo),
            (tr("Opacidad relativa","Relative opacity"),Range::Strength),
        ].into_iter().enumerate(){
            if i==1 && v.solid {break;}
            let row=top+step*(3+i) as f32;
            u.label(label,[left,row,lw,step-4.],PAPER,false);
            u.slider([rx,row,rw,step-4.],range);
        }
        hint=tr("Solo cambia la vista. El mundo se conserva.","Preview only. World blocks stay unchanged.").into();
    } else if p.page==Page::Materials && p.progress.is_none() && p.supplies.is_empty() {
        hint=tr("Fija una guía en supervivencia para ver materiales.","Pin a survival guide to see materials.").into();
        u.placeholder([left,top,w-18.,body-26.],tr("Sin guía fija","No pinned guide"),tr("Construye en supervivencia","Build in Survival"));
        u.button([left,bottom-22.,w-18.,20.],tr("Guía y capas","Guide & layers"),Tab(Page::Guide),TILE);
    } else if p.page==Page::Materials {
        u.button([left,y+33.,40.,17.],"TSV",MatExport,TILE);
        if let Some(layer)=&p.layer_supplies {
            if w>=350. {u.label(tr("Materiales","Materials"),[left+46.,y+33.,w-256.,17.],PAPER,false);}
            u.button([right-197.,y+33.,54.,17.],tr("Plano","Plan"),MatScope(false),if p.mat_layer{TILE}else{ACTIVE});
            u.button([right-139.,y+33.,70.,17.],&format!("Y {}",layer.y),MatScope(true),if p.mat_layer{ACTIVE}else{TILE});
            u.button([right-65.,y+33.,56.,17.],tr("Volver","Back"),Tab(Page::Project),TILE);
        } else {
            u.label(tr("Materiales del plano","Plan materials"),[left+46.,y+33.,w-148.,17.],PAPER,false);
            u.button([right-91.,y+33.,82.,17.],tr("Volver","Back"),Tab(Page::Project),TILE);
        }
        rows=u.materials(p,[left,top,w-18.,body],&mut icon);
        let (_,unknown)=p.material_rows();
        hint=if unknown>0 {format!("{unknown} {}",tr("bloques sin verificar. Acércate al plano.","unchecked blocks. Move closer to the plan."))}
            else if p.bag.is_none() {tr("Inventario no disponible","Inventory unavailable").into()}
            else {tr("Stacks + sueltos: solo lo que falta conseguir.","Stacks + loose: amount still to collect.").into()};
    } else if let Some(action)=p.confirm {
        u.targets.retain(|&(_,a)|a==Close);
        let mid=y+(h+24.)*0.5;
        u.cube(x+w*0.5,mid-55.,11.);
        let title=match action {
            Hide=>tr("¿Quitar la guía?","Remove guide?"),Show=>tr("¿Reemplazar la guía?","Replace guide?"),
            _=>tr("¿Colocar bloques reales?","Place real blocks?"),
        };
        u.label(title,[left,mid-24.,w-18.,15.],PAPER,true);
        if let Some(pose)=p.live {
            let [a,b,c]=pose.min;
            u.label(&format!("{}  {a}  {b}  {c}",tr("Origen","Origin")),[left,mid-6.,w-18.,14.],PAPER,true);
        }
        u.label(if action!=Place {tr("Se cierra la vista. El mundo no cambia.","Closes the preview. World blocks stay unchanged.")}else if p.overlay {tr("Reemplaza bloques y protege contenedores.","Replace blocks and protect containers.")} else {tr("Los obstáculos detienen la operación.","Obstacles stop placement.")},[left,mid+8.,w-18.,14.],MUTED,true);
        u.button([x+w/2.-102.,mid+28.,99.,21.],tr("Cancelar","Cancel"),Cancel,TILE);
        u.button([x+w/2.+3.,mid+28.,99.,21.],tr("Confirmar","Confirm"),Confirm,BLUE);
        hint=tr("Esc para cancelar","Esc to cancel").to_string();
    } else if p.page==Page::Builds {
        let back=if p.folder.is_empty(){0.}else{22.};
        if back>0. {u.button([left,y+33.,19.,17.],"<",Parent,TILE);}
        let folder=if p.folder.is_empty(){tr("Mis planos","My plans")}else{p.folder.rsplit('/').next().unwrap_or(&p.folder)};
        u.label(folder,[left+back,y+33.,w-238.-back,17.],PAPER,false);
        u.button([right-222.,y+33.,61.,17.],&format!("{} ▾",p.order.label(p.lang)),ChooseOrder,TILE);
        u.button([right-158.,y+33.,81.,17.],tr("Importar...","Import..."),OpenFolder,TILE);
        u.button([right-74.,y+33.,65.,17.],tr("Actualizar","Refresh"),Refresh,TILE);
        let list_width=if p.selected.is_some(){lw}else{w-18.};
        (rows,offset)=u.listing(p,[left,top,list_width,body]);
        if let Some(sample)=&p.selected {
            u.sample([rx,top,rw,body-23.],sample,p.angle);
            u.button([rx,bottom-20.,rw,20.],tr("Cargar plano","Load build"),Show,BLUE);
        }
        hint=if p.order==crate::shelf::Order::Blocks && p.indexed<p.entries.len() {
            format!("{} {}/{}",tr("Contando bloques","Counting blocks"),p.indexed,p.entries.len())
        }else if let Some(active)=p.current.as_ref().filter(|_|p.live.is_some()) {
            format!("{} · {}",tr("Activo","Active"),active.name)
        }else{format!("{ROOT}{}",p.folder)};
    } else if let Some(sample)=p.preview.as_ref().filter(|_|p.page==Page::Project) {
        u.sample([left,top,w-18.,body],sample,p.angle);
        u.button([right-105.,y+31.,96.,19.],tr("Volver","Back"),Tab(Page::Project),TILE);
        hint=tr("La miniatura no mueve el plano.","The preview does not move the plan.").into();
    } else if p.page==Page::Project && p.live.is_none() && p.current.is_none(){
        u.label(tr("Abrir un plano","Open a plan"),[left,y+32.,w-18.,18.],PAPER,false);
        u.recess([left,top,w-18.,62.],TILE);
        u.label(tr("Elige un archivo de Builds o importa uno nuevo.","Choose a build or import a new file."),[left+5.,top+6.,w-28.,16.],PAPER,false);
        u.label(".schem  /  .schematic  /  .litematic",[left+5.,top+23.,w-28.,14.],MUTED,false);
        u.label(ROOT,[left+5.,top+39.,w-28.,15.],MUTED,false);
        u.button([left,top+68.,lw,20.],tr("Abrir Builds","Open Builds"),Tab(Page::Builds),BLUE);
        u.button([rx,top+68.,rw,20.],tr("Importar...","Import..."),OpenFolder,TILE);
        u.label(tr("Copiar una selección del mundo","Copy a selection from the world"),[left,top+100.,w-18.,18.],PAPER,false);
        u.label("/flab pos1    /flab pos2    /flab copy",[left,top+120.,w-18.,16.],MUTED,false);
        hint=tr("Selecciona las dos esquinas antes de copiar.","Select both corners before copying.").into();
    } else if p.page==Page::Project {
        let live=p.live.is_some();
        let pinned=p.stats.is_some();
        let status=if pinned {tr("Guía fija","Pinned guide")}else if live {tr("Vista previa","Preview")}
            else {tr("Sin guía activa","No active guide")};
        if p.current.is_some() {
            u.button([left,y+30.,lw,20.],tr("Miniatura","Preview"),Preview,TILE);
        }else {u.label(status,[left,y+30.,lw,20.],MUTED,false);}
        u.button([rx,y+30.,rw,20.],tr("Importar plano","Import plan"),Tab(Page::Builds),TILE);
        if let Some(plan)=&p.current {
            let [a,b,c]=plan.pose.with_span(plan.clip.span).output_size();
            let name=plan.name.rsplit('/').next().unwrap_or(&plan.name);
            let kind=name.rsplit_once('.').map_or(tr("Copia","Copy"),|v|v.1);
            u.fill([left,top,lw,body-25.],TILE);
            u.label(name,[left+5.,top,lw-10.,17.],PAPER,false);
            u.label(&format!("{kind} · {a}×{b}×{c}"),[left+5.,top+17.,lw-10.,13.],MUTED,false);
            let mut count=format!("{} {}",plan.clip.count,tr("bloques","blocks"));
            if let Some(stats)=p.stats {
                let fraction=stats.done as f32/stats.total.max(1) as f32;
                count.push_str(&format!(" · {:.1}%",100.*fraction));
                bar(u.d,[left+5.,top+49.,lw-10.,5.].map(|v|v*scale),fraction,GREEN);
                let missing=stats.total.saturating_sub(stats.done+stats.wrong+stats.unknown);
                for (i,(title,n,tint)) in [(tr("Correctos","Correct"),stats.done,GREEN),(tr("Faltantes","Missing"),missing,GOLD),
                    (tr("Incorrectos","Incorrect"),stats.wrong,RED),(tr("Sin verificar","Unchecked"),stats.unknown,MUTED)].into_iter().enumerate(){
                    let row=top+59.+i as f32*15.;
                    u.label(title,[left+5.,row,lw-59.,14.],tint,false);
                    u.label(&n.to_string(),[left+lw-54.,row,52.,14.],PAPER,true);
                }
            } else {
                u.label(status,[left+5.,top+54.,lw-10.,16.],PAPER,false);
                if let Some(pose)=p.live {
                    let [a,b,c]=pose.min;
                    u.label(&format!("X {a}  Y {b}  Z {c}"),[left+5.,top+72.,lw-10.,15.],MUTED,false);
                    u.label(&crate::scene::Scene::from_pose(pose).orientation(p.lang),[left+5.,top+89.,lw-10.,15.],MUTED,false);
                }
            }
            u.label(&count,[left+5.,top+31.,lw-10.,16.],PAPER,false);
            u.field([left,bottom-19.,lw-52.,19.],&p.filename,tr("Nombre...","Name..."),Name,p.focus);
            u.button([left+lw-50.,bottom-19.,50.,19.],tr("Guardar","Save"),Save,TILE);
        }else {u.placeholder([left,top,lw,body],tr("Sin plano","No plan"),"/flab copy");}
        if live {
            let step=(body/6.).min(33.);
            let bh=step-3.;
            let bw=(rw-3.)/2.;
            u.button([rx,top,rw,bh],tr("Continuar construcción","Continue building"),Close,BLUE);
            u.button([rx,top+step,rw,bh],tr("Editar guía","Edit guide"),Tab(Page::Guide),TILE);
            u.button([rx,top+step*2.,bw,bh],"Gizmo",Move,TILE);
            u.button([rx+bw+3.,top+step*2.,bw,bh],"Rings",Rings,TILE);
            u.mode_card([rx-3.,top+step*3.-2.,rw+6.,step+bh+4.]);
            if p.survival {
                u.button([rx,top+step*3.,rw,bh],if p.smart {tr("Smart · Sí","Smart · On")}else{tr("Smart · No","Smart · Off")},ToggleSmart,if p.smart{ACTIVE}else{TILE});
                u.button([rx,top+step*4.,rw,bh],if pinned {tr("Materiales","Materials")}else{tr("Fijar guía","Pin guide")},if pinned{Tab(Page::Materials)}else{Guide},TILE);
            }else {
                u.button([rx,top+step*3.,rw,bh],tr("Comprobar","Check"),Check,TILE);
                u.button([rx,top+step*4.,rw,bh],tr("Colocar...","Place..."),Place,TILE);
            }
            u.button([rx,top+step*5.,rw,bh],tr("Quitar guía...","Remove guide..."),Hide,TILE);
        }else if p.current.is_some(){u.button([rx,top,rw,21.],tr("Volver a mostrar","Show again"),Paste,BLUE);}
        hint=if p.focus==Some(Name){format!("{ROOT}{}",p.folder)}else if let Some(pose)=p.live {
            let [a,b,c]=pose.min;format!("{status} · {} {a} {b} {c} · {}",tr("Origen","Origin"),p.progress.as_deref().unwrap_or(""))
        }else{tr("Importa un archivo o copia una selección.","Import a file or copy a selection.").into()};
    } else {
        u.button([left,top,lw,19.],tr("Renderizado","Rendering"),Tab(Page::Rendering),TILE);
        u.button([left,top+24.,lw,19.],"Smart Outline",Tab(Page::Outline),TILE);
        let d=p.rendering.outline.mode(p.survival);
        u.switch([left,top+47.,lw,18.],tr("Holograma","Hologram"),d.models(),Outline(crate::outline::Change::Models));
        u.switch([left,top+68.,lw,18.],"Outline",d.outlines(),Outline(crate::outline::Change::Lines));
        if let Some(pose)=p.live {
            u.button([left,top+89.,lw,18.],if p.folded {"+ XYZ"}else{"− XYZ"},Fold,PANEL);
            if !p.folded {
                let col=(lw-4.)/3.;
                for (a,label) in ["X","Y","Z"].into_iter().enumerate(){
                    let x=left+a as f32*(col+2.);
                    u.label(label,[x,top+108.,col,12.],crate::render::AXIS_COLORS[a],true);
                    u.numeric([x,top+121.,col,18.],Range::Coord(a));
                    u.numeric([x,top+141.,col,18.],Range::Turn(a));
                }
                u.label(&crate::scene::Scene::from_pose(pose).orientation(p.lang),[left,top+160.,lw,15.],MUTED,false);
            }
        }
        let location=if let Some(s)=&p.progress {s.clone()}else if let Some(pose)=p.live {
            let [a,b,c]=pose.min;format!("{}  {a}  {b}  {c}",tr("Origen","Origin"))
        } else {tr("Portapapeles","Clipboard").to_string()};
        u.label(&location,[left,y+33.,w-if p.survival {183.}else{143.},17.],MUTED,false);
        if p.survival {
            u.button([right-168.,y+33.,84.,17.],tr("Ajustes Smart","Smart Building"),Tab(Page::Building),TILE);
            if p.progress.is_some(){u.button([right-81.,y+33.,72.,17.],tr("Materiales","Materials"),Tab(Page::Materials),BLUE);}
            else {u.label(tr("Supervivencia","Survival"),[right-81.,y+33.,72.,17.],GREEN,true);}
        } else {
            u.button([right-128.,y+33.,58.,17.],tr("Deshacer","Undo"),Undo,TILE);
            u.button([right-67.,y+33.,58.,17.],tr("Rehacer","Redo"),Redo,TILE);
        }
        if p.live.is_some() {
            let bw=((rw-4.)/2.).floor();
            let bh=if p.survival && p.progress.is_some() {((body-21.)/6.).floor().min(29.)}
                else {((body-17.)/5.).floor().min(29.)};
            let step=bh+4.;
            for (i,(name,action)) in [("Gizmo",Move),("Rings",Rings),
                (tr("Girar 90°","Turn 90°"),Rotate),(tr("Espejo X","Mirror X"),Flip)].into_iter().enumerate() {
                u.button([rx+(i%2) as f32*(bw+4.),top+(i/2) as f32*step,bw,bh],name,action,TILE);
            }
            u.mode_card([rx-3.,top+2.*step-2.,rw+6.,bottom-(top+2.*step)+4.]);
            if p.survival {
                if p.progress.is_some() {
                    u.button([rx,top+2.*step,bw,bh],tr("Bajar","Down"),Layer(-1),TILE);
                    u.button([rx+bw+4.,top+2.*step,bw,bh],tr("Subir","Up"),Layer(1),TILE);
                    let all=tr("Todas las capas","All layers");
                    let caption=format!("{all} · {}",p.shortcut(Key::AllLayers));
                    u.button([rx,top+3.*step,rw,bh],&caption,Layer(0),ACTIVE);
                    u.button([rx,top+4.*step,bw,bh],tr("Anterior","Prev error"),Navigate(-1),TILE);
                    u.button([rx+bw+4.,top+4.*step,bw,bh],tr("Siguiente","Next error"),Navigate(1),TILE);
                } else {
                    u.label(tr("Construye a mano","Build by hand"),[rx,top+2.*step,rw,bh],GREEN,true);
                    u.button([rx,top+3.*step,rw,bh],tr("Fijar guía","Pin guide"),Guide,BLUE);
                }
                if p.progress.is_some() {
                    let title=if p.smart {tr("Smart · Sí","Smart · On")}else{tr("Smart · No","Smart · Off")};
                    u.button([rx,bottom-bh,bw,bh],title,ToggleSmart,if p.smart {ACTIVE}else{TILE});
                    u.button([rx+bw+4.,bottom-bh,bw,bh],tr("Ocultar","Hide"),Hide,TILE);
                } else {u.button([rx,bottom-bh,rw,bh],tr("Ocultar","Hide"),Hide,TILE);}
            } else {
                u.button([rx,top+2.*step,bw,bh],tr("Comprobar","Check"),Check,TILE);
                u.button([rx+bw+4.,top+2.*step,bw,bh],tr("Ocultar","Hide"),Hide,TILE);
                u.button([rx,top+3.*step,rw,bh],if p.overlay {tr("Superponer · Sí","Overlay · On")} else {tr("Superponer · No","Overlay · Off")},Overlay,if p.overlay {ACTIVE}else{TILE});
                u.button([rx,bottom-bh,rw,bh],tr("Colocar...","Place..."),Place,BLUE);
            }
        } else if p.current.is_some() {
            u.button([rx,top,rw,21.],tr("Volver a mostrar","Show again"),Paste,BLUE);
        } else {
            u.button([rx,top,rw,21.],tr("Buscar un plano","Find a plan"),Tab(Page::Builds),BLUE);
        }
        hint=if p.focus==Some(Name) {format!("{} {ROOT}{}",tr("Guardar en","Save to"),p.folder)}
             else if p.survival && p.progress.is_some() {
                 let auto=tr("/flab error auto vuelve al más cercano.","/flab error auto selects the nearest error.");
                 format!("{} / {} · {auto}",p.shortcut(Key::Up),p.shortcut(Key::Down))
             }
             else if p.survival {tr("Fija la guía para consultar materiales y progreso.","Pin the guide for materials and progress.").into()}
             else if p.overlay {tr("Se reemplazan bloques. El aire deja el mundo intacto.","Blocks are replaced. Air leaves the world intact.").into()}
             else {tr("Girar 90° cambia el plano en el mundo.","Turn 90° rotates the plan in the world.").into()};
    }
    u.fill([x+4.,y+h-20.,w-9.,15.],DARK);
    let (msg,tint)=if p.capture.is_some(){(tr("Pulsa la nueva combinación · Esc cancela","Press a new combination · Esc cancels"),PAPER)}else if let Some((s,err))=p.notice.as_ref().filter(|(_,err)|*err || p.prefs.notices) {(s.as_str(),if *err{GOLD}else{GREEN})}
        else if let Some(s)=p.pose_error.as_deref() {(s,RED)}
        else if let Some(s)=p.key_warning.as_deref().filter(|_|p.confirm.is_none() && matches!(p.page,Page::Controls|Page::Guide)) {(s,GOLD)}
        else{(hint.as_str(),MUTED)};
    let footer=[left,y+h-20.,w-18.,15.];
    u.label(msg,footer,tint,false);
    // Only expand the selected plan's own message, never a later error.
    if let Some(file)=p.selected.as_ref().filter(|f|p.page==Page::Builds && !p.dropdown &&
        p.confirm.is_none() && inside(footer,u.mouse) && f.clip.ignored>0 &&
        crate::shelf::report_title(&f.clip,p.lang)==msg) {
        let lines=file.clip.cargo_lines(p.lang);
        let height=lines.len() as f32*13.+8.;
        let top=footer[1]-height-2.;
        u.recess([left,top,w-18.,height],DARK);
        for (i,line) in lines.iter().enumerate() {
            u.label(line,[left+5.,top+4.+i as f32*13.,w-28.,13.],PAPER,false);
        }
    }
    if p.dropdown && p.page==Page::Builds {
        use crate::shelf::Order::*;
        u.targets.clear();
        u.recess([right-224.,top-6.,88.,124.],DARK);
        for (i,o) in [Name,Recent,Largest,Smallest,Format,Blocks].into_iter().enumerate(){
            u.button([right-222.,top-4.+i as f32*20.,84.,19.],o.label(p.lang),SetOrder(o),if p.order==o{ACTIVE}else{PANEL});
        }
    }
    for (r,_) in &mut u.targets {*r=r.map(|v|v*scale);}
    (u.targets,rows,offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::Entry;
    use std::sync::Arc;
    struct TestDraw([f32;2],usize);
    impl DrawContext for TestDraw {
        fn size(&self)->[f32;2]{self.0}
        fn fill(&mut self,[x,y,w,h]:Rect,_:u32) {
            assert!(x>=0. && y>=0. && w>0. && h>0. && x+w<=self.0[0] && y+h<=self.0[1]);
        }
        fn fill_gradient(&mut self,r:Rect,c:u32,_:u32){self.fill(r,c);}
        fn quad(&mut self,_:[[f32;2];4],_:u32){}
        fn text_width(&self,v:&str)->f32 {v.chars().count() as f32*6.}
        fn text(&mut self,_:&str,[x,y]:[f32;2],_:u32,_:bool) {assert!(x>=0. && y>=0. && y+8.<=self.0[1]);}
        fn text_scaled(&mut self,v:&str,at:[f32;2],c:u32,b:bool,_:f32){self.text(v,at,c,b);}
        fn draw_scene_with_quads(&mut self,bounds:Rect,scene:&mod_api::Scene,v:SceneView,faces:&[mod_api::SceneTexturedQuad])
            ->Result<(),mod_api::SceneWithQuadsError>{
            assert!(!faces.is_empty() && faces.len()<=mod_api::SCENE_MAX_TEXTURED_QUADS);
            self.draw_scene(bounds,scene,v).map_err(mod_api::SceneWithQuadsError::Scene)
        }
        fn draw_scene(&mut self,[x,y,r,b]:Rect,_:&mod_api::Scene,v:SceneView)->Result<(),mod_api::SceneError>{
            self.fill([x,y,r-x,b-y],0);
            assert!(v.scale.is_finite() && v.scale>0.);
            self.1+=1;
            Ok(())
        }
    }

    struct ModeDraw {
        inner:TestDraw,
        cards:Vec<Rect>,
    }
    impl DrawContext for ModeDraw {
        fn size(&self)->[f32;2]{self.inner.size()}
        fn fill(&mut self,r:Rect,c:u32){
            self.inner.fill(r,c);
            if c==MODE_CARD_EDGE {self.cards.push(r);}
        }
        fn fill_gradient(&mut self,r:Rect,c:u32,_:u32){self.fill(r,c);}
        fn quad(&mut self,v:[[f32;2];4],c:u32){self.inner.quad(v,c);}
        fn text_width(&self,s:&str)->f32{self.inner.text_width(s)}
        fn text(&mut self,s:&str,at:[f32;2],c:u32,b:bool){self.inner.text(s,at,c,b);}
        fn text_scaled(&mut self,s:&str,at:[f32;2],c:u32,b:bool,scale:f32){
            self.inner.text_scaled(s,at,c,b,scale);
        }
    }

    #[test]
    fn mode_cards_track_filtered_and_scrolled_controls_without_new_targets(){
        for lang in [Language::Spanish,Language::English] {
            for size in [[292.,204.],[480.,270.],[960.,540.]] {
                for menu in [60,100,140] {
                    for (right,icons) in [(false,false),(true,true)] {
                        for (query,offset) in [("",0),("",3),("",usize::MAX),("smart",0),("no such action",0)] {
                            let mut p=Panel::default();
                            p.page=Page::Controls;p.lang=lang;p.prefs.menu=menu;
                            p.prefs.right=right;p.prefs.icons=icons;
                            p.key_query=query.into();p.key_offset=offset;
                            let mut d=ModeDraw{inner:TestDraw(size,0),cards:vec![]};
                            let (targets,rows,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|false);
                            let count=p.key_list().count();
                            let visible:Vec<_>=p.key_list().skip(offset.min(count.saturating_sub(rows))).take(rows).collect();
                            let groups:Vec<_>=visible.chunk_by(|a,b|a.group()==b.group()).collect();
                            assert_eq!(d.cards.len(),groups.len());
                            assert!(d.cards.windows(2).all(|rs|rs[0][1]+rs[0][3]<=rs[1][1]+0.001));
                            for (group,card) in groups.into_iter().zip(d.cards.iter()) {
                                for &key in group {
                                    for cmd in [Capture(key),Assign(key,false),Assign(key,true)] {
                                        let [x,y,w,h]=targets.iter().find(|(_,a)|*a==cmd).unwrap().0;
                                        assert!(x>=card[0] && y>=card[1] && x+w<=card[0]+card[2]+0.001 &&
                                            y+h<=card[1]+card[3]+0.001);
                                    }
                                }
                            }
                            assert_eq!(targets.iter().filter(|(_,a)|matches!(a,Capture(_))).count(),visible.len());
                            assert!(targets.iter().all(|(r,_)|!d.cards.contains(r)));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mode_cards_are_present_in_context_pages_at_both_game_modes(){
        for survival in [false,true] {
            for menu in [60,100,140] {
                for size in [[292.,204.],[480.,270.],[960.,540.]] {
                    let mut p=Panel::default();
                    p.prefs.menu=menu;p.survival=survival;
                    p.live=crate::scene::Pose::new([2,44,22],1,true);
                    if survival {p.progress=Some("Y 44".into());}
                    for page in [Page::Building,Page::Project,Page::Guide,Page::Outline] {
                        p.page=page;
                        let mut d=ModeDraw{inner:TestDraw(size,0),cards:vec![]};
                        let (targets,_,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|false);
                        assert_eq!(d.cards.len(),1,"{page:?} {survival}");
                        assert!(targets.iter().all(|(r,_)|!d.cards.contains(r)));
                    }
                }
            }
        }
    }

    #[test]
    fn every_scale_keeps_navigation_fixed_and_controls_inside_the_window(){
        for menu in 60..=140 {
            for size in [[292.,204.],[480.,270.],[960.,540.]] {
                for (right,icons) in [(false,false),(true,false),(false,true),(true,true)] {
                    let mut d=TestDraw(size,0);
                    let mut p=Panel::default();
                    p.prefs.menu=menu;p.prefs.right=right;p.prefs.icons=icons;
                    p.prefs.order.rotate_left(3);
                    p.lang=if icons {Language::English}else{Language::Spanish};
                    p.live=crate::scene::Pose::new([2,44,22],1,true);
                    p.survival=true;p.progress=Some("Y 44".into());
                    let mut navigation=None;
                    for page in Page::NAV.into_iter().chain([Page::Rendering,Page::Outline]){
                        p.page=page;
                        let (targets,_,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|false);
                        let first=targets[..9].to_vec();
                        assert_eq!(first[1].1,Tab(Page::Materials));
                        assert_eq!(navigation.get_or_insert_with(||first.clone()),&first);
                        for (i,&([x,y,w,h],cmd)) in targets.iter().enumerate(){
                            assert!(x>=0. && y>=0. && x+w<=size[0] && y+h<=size[1] && w>0. && h>0.);
                            if cmd==DragArea {continue;}
                            for &([a,b,u,v],other) in &targets[i+1..] {
                                assert!(x+w<=a+0.001 || a+u<=x+0.001 || y+h<=b+0.001 || b+v<=y+0.001,
                                    "{page:?} {menu} {cmd:?} overlaps {other:?}");
                            }
                        }
                    }
                    p.prefs.hud=menu;
                    let keys=crate::shortcuts::Hints{items:vec![("Ctrl+M".into(),"Move"),("Inicio".into(),"Todas")],warning:None};
                    p.prefs.draw(&mut d,&[("FinterLab · 24×24×24 · Y90°",PAPER)],Some(0.3),Some(&keys));
                }
            }
        }
    }
    #[test]
    fn numbers_drag_type_reject_invalid_and_preserve_other_channels(){
        use crate::outline::Change;
        for (range,text,action) in [
            (Range::Menu,"119",Preference(crate::interface::Edit::Menu(19))),
            (Range::Coord(0),"-76",Coord(0,-86)),(Range::Turn(2),"-90",Turn(2,-90)),
            (Range::Slot,"8",SmartSlot(8)),(Range::Hex(1),"#123aBC",Outline(Change::Rgb(1,0x123abc))),
            (Range::Channel(0,1),"10",Outline(Change::Rgb(0,0x420aff))),
        ]{
            let mut p=Panel::default();p.live=crate::scene::Pose::new([10;3],0,false);
            p.targets.push(([20.,20.,70.,18.],Slider(range)));
            p.click([50.,25.]);p.release_slider([50.,25.]);
            for c in text.chars(){p.push(Some(c));}
            p.key("key.keyboard.enter");
            assert_eq!(p.pending,Some(action));
        }
        for (r,s) in [(Range::Turn(0),"45"),(Range::Hex(0),"xyz"),(Range::Coord(2),"30000000"),
            (Range::Width,"0"),(Range::Menu,"141"),(Range::Slot,"-1"),(Range::Opacity,"1.2")]{
            let mut p=Panel::default();p.number=Some((r,s.into()));
            p.key("key.keyboard.enter");
            assert!(p.pending.is_none() && p.notice.unwrap().1);
            p.notice=None;p.key("key.keyboard.escape");assert!(p.number.is_none());
        }
        let mut p=Panel::default();
        p.targets.push(([0.,0.,90.,20.],Slider(Range::Coord(1))));
        p.click([15.,5.]);p.drag_to([24.,10.]);p.release_slider([24.,10.]);
        assert_eq!(p.pending,Some(Coord(1,3)));
    }
    #[test]
    fn navigation_scale_and_tooltips_in_both_languages(){
        for lang in [Language::Spanish,Language::English] {
            for size in [[292.,204.],[427.,240.],[640.,360.],[1280.,720.]] {
                for menu in [60,100,140] {
                    let mut p=Panel::default();
                    p.lang=lang;
                    p.prefs.menu=menu;
                    let mut d=TestDraw(size,0);
                    for page in Page::NAV {
                        let (targets,_,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|panic!("hidden icon"));
                        let [x,y,w,h]=targets.iter().find(|(_,c)|*c==Tab(page)).unwrap().0;
                        p.targets=targets;
                        p.click([x+w/2.,y+h/2.]);
                        assert_eq!(p.page,page);
                        let (targets,_,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|panic!("hidden icon"));
                        for &([x,y,w,h],action) in &targets {
                            assert!(x>=0. && y>=0. && w>0. && h>0. && x+w<=size[0] && y+h<=size[1]);
                            assert!(!crate::tips::message(&p,action).is_empty());
                            let mouse=[x+w/2.,y+h/2.];
                            p.hover=crate::tips::draw(&mut d,&p,&targets,mouse,100);
                            assert!(crate::tips::draw(&mut d,&p,&targets,mouse,450).is_some());
                            p.hover=crate::tips::draw(&mut d,&p,&targets,[0.;2],451);
                            assert!(p.hover.is_none());
                        }
                    }
                    assert_eq!(d.1,0);
                }
            }
        }
    }

    #[test]
    fn ranges_commit_at_release_and_do_not_resize_during_drag(){
        for (page,range) in [(Page::Settings,Range::Menu),(Page::Hud,Range::Hud),(Page::Rendering,Range::Gizmo),
            (Page::Rendering,Range::Strength),(Page::Outline,Range::Width),(Page::Outline,Range::Opacity)] {
            let mut p=Panel::default();
            p.page=page;
            p.rendering.solid=false;
            p.targets=paint(&mut TestDraw([410.,240.],0),[0.;2],&p,|_,_,_,_|false).0;
            let [x,y,w,h]=p.targets.iter().find(|(_,c)|*c==Slider(range)).unwrap().0;
            let before=range.value(&p);
            p.click([x+w/2.,y+h/2.]);
            p.drag_to([900.,y]);
            assert_eq!(p.sliding.unwrap().2,range.limits().1);
            assert_eq!(range.value(&p),before);
            assert!(p.pending.is_none());
            p.release_slider([-2.,y]);
            assert_eq!(p.pending,Some(range.adjust(range.limits().0-before)));
            assert!(p.sliding.is_none());
        }
    }
    #[test]
    fn hud_drag_clamps_independently_of_menu_scale(){
        for menu in [60,100,140] {
            let mut p=Panel::default();
            p.page=Page::Hud;
            p.prefs.menu=menu;
            p.targets=paint(&mut TestDraw([640.,360.],0),[0.;2],&p,|_,_,_,_|false).0;
            let [x,y,w,h]=p.targets.iter().find(|(_,c)|*c==DragHud).unwrap().0;
            p.click([x+w/2.,y+h/2.]);
            p.drag_to([900.,-400.]);
            assert_eq!(p.prefs.anchor(),[100,0]);
            p.drag_to([-40.,900.]);
            assert_eq!(p.prefs.anchor(),[0,100]);
            p.prefs.change(crate::interface::Edit::Hud(80));
            assert_eq!((p.prefs.hud,p.prefs.menu),(140,menu));
            assert_eq!(p.prefs.bounds([0.,0.,80.,30.],[150.,10.]),[0.,20.,80.,10.]);
            p.prefs.change(crate::interface::Edit::ResetHud);
            assert_eq!((p.prefs.corner,p.prefs.hud,p.prefs.menu),(5,100,menu));
        }
    }

    #[test]
    fn classic_removing_or_replacing_a_pinned_guide_requires_confirmation(){
        let mut p=Panel::default();
        p.live=crate::scene::Pose::new([0;3],0,false);
        p.stats=Some(Default::default());
        p.survival=true;
        for action in [Hide,Show] {
            p.queue(action);
            assert_eq!(p.confirm,Some(action));
            p.key("key.keyboard.enter");
            assert!(p.pending.is_none());
            p.key("key.keyboard.escape");
            assert!(p.confirm.is_none() && p.pending.is_none());
        }
        p.queue(Place);
        assert!(p.confirm.is_none() && p.pending.is_none());
    }

    #[test]
    fn outline_controls_fit_and_return_to_graphics() {
        for lang in [Language::Spanish,Language::English] {
            for size in [[292.,204.],[640.,360.]] {
                let mut p=Panel::default();
                p.lang=lang;
                p.survival=true;
                let mut d=TestDraw(size,0);
                p.queue(Tab(Page::Rendering));
                assert!(paint(&mut d,[0.;2],&p,|_,_,_,_|false).0.iter().any(|(_,c)|*c==Tab(Page::Outline)));
                p.queue(Tab(Page::Outline));
                p.targets=paint(&mut d,[0.;2],&p,|_,_,_,_|false).0;
                let controls:Vec<_>=p.targets.iter().filter(|(_,c)|matches!(c,Outline(_))).collect();
                assert_eq!(controls.len(),11);
                assert_eq!(p.targets.iter().filter(|(_,c)|matches!(c,Pick(_))).count(),3);
                for &([x,y,w,h],cmd) in controls {
                    let mut clicked=p.clone();
                    clicked.click([x+w/2.,y+h/2.]);
                    assert_eq!(clicked.pending,Some(cmd));
                }
                assert!(p.key("key.keyboard.escape") && p.page==Page::Guide);
            }
        }
    }
    #[test]
    fn graphics_tab_has_live_targets_and_only_shows_strength_for_holograms(){
        for lang in [Language::Spanish,Language::English] {
            for size in [[292.,204.],[320.,240.],[640.,360.]] {
                let mut ui=Panel::default();
                ui.lang=lang;
                ui.page=Page::Guide;
                let mut d=TestDraw(size,0);
                ui.targets=paint(&mut d,[0.;2],&ui,|_,_,_,_|false).0;
                let &([x,y,w,h],_)=ui.targets.iter().find(|(_,c)|*c==Tab(Page::Rendering)).unwrap();
                ui.click([x+w/2.,y+h/2.]);
                assert_eq!(ui.page,Page::Rendering);
                for solid in [true,false] {
                    ui.rendering.solid=solid;
                    ui.targets=paint(&mut d,[0.;2],&ui,|_,_,_,_|false).0;
                    for action in [RenderMode,Faces,Frustum,GizmoSize(-10),GizmoSize(10),Strength(-5),Strength(5)] {
                        let target=ui.targets.iter().find(|(_,c)|*c==action);
                        if solid && matches!(action,Strength(_)) {assert!(target.is_none());continue;}
                        let [x,y,w,h]=target.unwrap().0;
                        let mut clicked=ui.clone();
                        clicked.click([x+w/2.,y+h/2.]);
                        assert_eq!(clicked.pending,Some(action));
                    }
                    assert!(!ui.targets.iter().any(|(_,c)|matches!(c,Place|Confirm|Undo|Redo|Show)));
                }
                ui.key("key.keyboard.escape");
                assert_eq!(ui.page,Page::Guide);
            }
        }
    }
    #[test]
    fn survival_shows_read_only_tools_and_pages_at_small_gui_scales() {
        let mut p=Panel::default();
        p.page=Page::Project;
        p.survival=true;
        p.live=crate::scene::Pose::new([0;3],0,false);
        let mut d=TestDraw([292.,204.],0);
        let (buttons,_,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|false);
        assert!(buttons.iter().any(|(_,c)|*c==Guide));
        assert!(!buttons.iter().any(|(_,c)|matches!(c,Place|Confirm|Undo|Redo|Overlay)));
        p.progress=Some("Y 12".into());
        p.supplies=Arc::new(vec![crate::survival::Material{
            id:"minecraft:dark_oak_planks".into(),total:65,placed:0,need:65,have:Some(10)};30]);
        let (buttons,_,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|false);
        assert!(buttons.iter().any(|(_,c)|*c==Tab(Page::Materials)));
        p.queue(Tab(Page::Materials));
        let (buttons,rows,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|false);
        p.rows=rows;
        assert!(buttons.iter().any(|(_,c)|*c==MatNext));
        assert!(p.key("key.keyboard.page.down"));
        assert_eq!(p.mat_offset,rows);
        assert!(p.key("key.keyboard.escape"));
        assert!(p.page==Page::Project);
    }

    #[test]
    fn material_icons_use_the_visible_page_and_leave_space_for_counts() {
        let mut p=Panel::default();
        p.page=Page::Project;p.page=Page::Materials;p.survival=true;
        p.supplies=Arc::new((0..38).map(|i|crate::survival::Material{
            id:format!("minecraft:material_{i}"),total:64,placed:0,need:64,have:Some(0)
        }).collect());
        for size in [[292.,204.],[320.,240.],[640.,360.],[960.,540.]] {
            let mut d=TestDraw(size,0);
            p.mat_offset=0;
            let mut calls=Vec::new();
            let (buttons,rows,_)=paint(&mut d,[0.;2],&p,|id,_,at,s| {
                calls.push((id.to_owned(),at,s));true
            });
            assert!(rows>0 && rows<38);
            assert_eq!(calls.len(),rows);
            let next=buttons.iter().find(|(_,c)|*c==MatNext).unwrap().0;
            for (i,(id,[x,y],s)) in calls.iter().enumerate() {
                assert_eq!(id,&format!("minecraft:material_{i}"));
                assert!(*s>0. && *s<=19.);
                assert!(*x>=0. && *y>=0. && *x+s<=size[0] && *y+s<=next[1]);
                if i>0 {assert!(*y>=calls[i-1].1[1]+16.);}
            }
            p.mat_offset=rows;
            let mut ids=Vec::new();
            paint(&mut d,[0.;2],&p,|id,_,_,_|{ids.push(id.to_owned());false});
            assert_eq!(ids.first().unwrap(),&format!("minecraft:material_{rows}"));
            assert_eq!(ids.len(),rows.min(38-rows));
        }
    }

    #[test]
    fn material_scope_has_independent_icons_counts_and_pagination() {
        let mut p=Panel::default();
        p.survival=true;p.page=Page::Project;p.page=Page::Materials;
        let stone=crate::survival::Material{id:"minecraft:stone".into(),total:8,placed:0,need:8,have:None};
        p.supplies=Arc::new(vec![stone;38]);
        p.unverified=19;
        p.layer_supplies=Some(crate::shelf::LayerSupplies{y:-55,unverified:1,
            rows:Arc::new(vec![crate::survival::Material{id:"minecraft:glass".into(),total:1,placed:0,need:1,have:Some(2)}])});
        for size in [[292.,204.],[320.,240.],[640.,360.]] {
            let mut d=TestDraw(size,0);
            let (buttons,rows,_)=paint(&mut d,[0.;2],&p,|id,_,_,_|id=="minecraft:stone");
            p.targets=buttons;p.rows=rows;
            assert_eq!(p.material_rows().1,19);
            let [x,y,_,_]=p.targets.iter().find(|(_,c)|*c==MatScope(true)).unwrap().0;
            p.mat_offset=rows;
            p.click([x+1.,y+1.]);
            assert_eq!(p.mat_offset,0);
            assert_eq!(p.material_rows().1,1);
            let mut seen=vec![];
            let (buttons,_,_)=paint(&mut d,[0.;2],&p,|id,_,_,_|{seen.push(id.to_string());true});
            assert_eq!(seen,["minecraft:glass"]);
            assert!(!buttons.iter().any(|(_,c)|matches!(c,MatNext|MatPrev)));
            p.queue(MatNext);
            assert_eq!(p.mat_offset,0);
            p.queue(MatScope(false));
            assert_eq!(p.material_rows().0.len(),38);
        }
    }

    #[test]
    fn library_editor_and_confirmation_fit_scaled_screens_and_hit_visible_buttons() {
        let mut p=Panel::default();
        let mut clip=crate::blueprint::Blueprint::new([1,1,1],vec!["minecraft:chest".into()],vec![1]).unwrap();
        clip.ignored=1;
        clip.notes.slots=1;
        let thumbnail=crate::thumbnail::Thumbnail::new(&clip,&[],&[false;2]);
        let name="Mi construcción en Chile · edición de verano.litematic".to_owned();
        let clip=Arc::new(clip);
        p.current=Some(Arc::new(crate::shelf::Project{name:name.clone(),clip:clip.clone(),pose:crate::scene::Pose::new([0;3],0,false).unwrap()}));
        p.selected=Some(Arc::new(Sample{name:name.clone(),clip,thumbnail}));
        p.live=crate::scene::Pose::new([17,-53,-12],0,false);
        p.entries=Arc::new((0..90).map(|_|Entry{name:name.clone(),kind:Kind::Lite,bytes:135}).collect());
        let selected=p.selected.clone();
        p.filter_files();
        p.selected=selected;
        for lang in [Language::Spanish,Language::English] {
          p.lang=lang;
          p.page=Page::Builds;
          let title=crate::shelf::report_title(&p.selected.as_ref().unwrap().clip,lang);
          p.notice=Some((title.to_owned(),true));
          p.queue(View(1));
          assert_eq!(p.notice.as_ref().unwrap().0,title);
          p.notice=None;
          for size in [[292.,204.],[320.,240.],[427.,240.],[480.,270.],[640.,360.],[960.,540.]] {
            let mut d=TestDraw(size,0);
            for (active,confirm,expected) in [(false,false,Show),(true,false,Place),(true,true,Confirm),(true,false,Navigate(1))] {
                p.page=if expected==Navigate(1){Page::Guide}else if active {Page::Project}else{Page::Builds};p.confirm=confirm.then_some(Place);
                p.survival=expected==Navigate(1);
                p.progress=p.survival.then(||"Todas · 0/2".into());
                let (targets,_,_)=paint(&mut d,[0.;2],&p,|_,_,_,_|false);
                assert!(targets.iter().any(|(_,click)|*click==expected));
                if !active {assert!(targets.iter().any(|(_,click)|*click==ChooseOrder));}
                if p.survival {
                    let mut smart=p.clone();
                    assert!(targets.iter().any(|(_,c)|*c==Tab(Page::Building)));
                    assert!(targets.iter().any(|(_,c)|*c==ToggleSmart));
                    smart.queue(Tab(Page::Building));
                    let (options,_,_)=paint(&mut d,[0.;2],&smart,|_,_,_,_|false);
                    for action in [ToggleSmart,SmartSlot(-1),SmartSlot(1),ToggleOrientation,ToggleVisual,ToggleStrict] {
                        let &([x,y,w,h],_)=options.iter().find(|(_,c)|*c==action).unwrap();
                        let mut clicked=smart.clone();
                        clicked.targets=options.clone();
                        clicked.click([x+w/2.,y+h/2.]);
                        assert_eq!(clicked.pending,Some(action));
                    }
                    assert!(smart.key("key.keyboard.escape") && smart.page==Page::Project);
                    assert!(targets.iter().any(|(_,c)|*c==Navigate(-1)));
                    let &([x,y,w,h],_)=targets.iter().find(|(_,c)|*c==Layer(0)).unwrap();
                    let mut clicked=p.clone();
                    clicked.targets=targets.clone();
                    clicked.click([x+w/2.,y+h/2.]);
                    assert_eq!(clicked.pending,Some(Layer(0)));
                    assert!(!targets.iter().any(|(_,c)|matches!(c,Place|Confirm|Undo|Redo)));
                }else{
                    assert!(!targets.iter().any(|(_,c)|*c==ToggleSmart));
                    assert!(!targets.iter().any(|(_,c)|*c==Layer(0)));
                }
                if confirm {assert!(targets.iter().all(|(_,c)|matches!(c,Confirm|Cancel|Close)));}
                for (i,&([x,y,w,h],c)) in targets.iter().enumerate() {
                    assert!(x>=0. && y>=0. && x+w<=size[0] && y+h<=size[1]);
                    for &([a,b,u,v],other) in &targets[i+1..] {
                        assert!(x+w<=a || a+u<=x || y+h<=b || b+v<=y,"{c:?} overlaps {other:?}");
                    }
                }
            }
            assert_eq!(d.1,1);
          }
        }
    }

    #[test]
    fn preview_camera_fits_all_eight_angles_without_rotating_blocks() {
        for span in [[9,3,8],[32,1,1],[1,32,1],[1,1,32]] {
            for step in 0..8 {
                let v=camera(span,step,[0.,0.,122.,74.]);
                assert_eq!(v.center,span.map(|s|s as f32/2.));
                let (s,c)=v.yaw.to_radians().sin_cos();
                let (t,u)=v.pitch.to_radians().sin_cos();
                for mask in 0..8 {
                    let [x,y,z]=std::array::from_fn(|i|v.center[i]*if mask&(1<<i)==0 {-1.}else{1.});
                    assert!((x*c+z*s).abs()*v.scale<61.);
                    assert!((y*u+(z*c-x*s)*t).abs()*v.scale<37.);
                }
            }
        }
    }
}
