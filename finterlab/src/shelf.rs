//! In-game library. Only input on our own screen queues work. File reads,
//! state resolution and world requests run on the next client tick.
use std::sync::Arc;
use mod_api::{ClientHost,ClientFolder,ConfigPath,ConfigEntryKind,ConfigFileError,Host,HostBlockStates};
use crate::{FinterLab,blueprint::Blueprint,clipboard,scene::{Action,Mode,Operation,Pose,Tool}};
pub const ID:&str="finterlab";
pub const ROOT:&str="horizon-mod-data/finterlab/";
pub type Rect=[f32;4];

use crate::{lang::Language,shortcuts::{Shortcut,Bindings}};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Kind { Folder,Schem,Lite }

#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub enum Order { #[default] Name, Largest, Smallest, Format, Recent, Blocks }
impl Order {
    pub fn label(self,lang:Language)->&'static str {
        match self {Self::Name=>"A–Z",Self::Largest=>lang.text("Mayor","Largest"),
            Self::Smallest=>lang.text("Menor","Smallest"),Self::Format=>lang.text("Tipo","Type"),Self::Recent=>lang.text("Reciente","Recent"),Self::Blocks=>lang.text("Bloques","Blocks")}
    }
}

impl Kind {
    fn of(file:&str)->Option<Self> {
        let (stem,ext)=file.rsplit_once('.')?;
        if stem.is_empty(){return None;}
        if ext.eq_ignore_ascii_case("schem") || ext.eq_ignore_ascii_case("schematic"){Some(Self::Schem)}
        else if ext.eq_ignore_ascii_case("litematic"){Some(Self::Lite)}
        else {None}
    }
}

#[derive(Debug,Clone)]
pub struct Entry {
    pub name:String,
    pub kind:Kind,
    pub bytes:u64,
}
pub fn relative(folder:&str,name:&str)->String {
    if folder.is_empty(){name.to_owned()}else{format!("{folder}/{name}")}
}
fn child(folder:&str,file:&str)->Result<ConfigPath,String> {
    if !ConfigPath::is_valid_name(file) {return Err("Nombre de archivo no válido.".into());}
    let path=relative(folder,file);
    ConfigPath::new(&path).map_err(|_|"Ruta no válida.".to_owned())
}

fn destination(folder:&str,name:&str)->Result<ConfigPath,String> {
    let mut stem=name.trim();
    if Kind::of(stem)==Some(Kind::Schem){stem=stem.rsplit_once('.').unwrap().0.trim();}
    if !ConfigPath::is_valid_name(stem) || stem.starts_with('.') || stem.chars().count()>48
        || Kind::of(stem).is_some() || stem.contains('§') {
        return Err("Escribe un nombre simple de hasta 48 caracteres, sin extensión.".into());
    }
    child(folder,&format!("{stem}.schem"))
}

fn directory(host:&dyn Host,folder:&str)->Result<(Vec<Entry>,bool),String> {
    let dir=if folder.is_empty(){ConfigPath::root()}else{
        ConfigPath::new(folder).map_err(|e|e.to_string())?
    };
    let fs=host.data_files();
    let mut entries=Vec::new();
    let mut cursor=None::<String>;
    let mut more=false;
    // Page the host service, never opening file contents during scans.
    for page in 0..=8 {
        let batch=match fs.list(&dir,cursor.as_deref(),128) {
            Ok(v)=>v,
            Err(ConfigFileError::NotFound) if folder.is_empty()=>break,
            Err(e)=>return Err(format!("No se pudo abrir la carpeta · {e}")),
        };
        let Some(last)=batch.last() else {break};
        if page==8 {more=true;break;}
        cursor=Some(last.name.clone());
        for item in batch {
            if !ConfigPath::is_valid_name(&item.name){continue;}
            let kind=match item.stat.kind {
                ConfigEntryKind::Folder=>Kind::Folder,
                ConfigEntryKind::File=>match Kind::of(&item.name){Some(k)=>k,None=>continue},
                _=>continue,
            };
            entries.push(Entry{name:item.name,kind,bytes:item.stat.len});
        }
    }
    entries.sort_by_cached_key(|e|(e.kind!=Kind::Folder,e.name.to_lowercase()));
    Ok((entries,more))
}

pub struct Project {
    pub name:String,
    pub clip:Arc<Blueprint>,
    pub pose:Pose,
}

pub fn report_title(clip:&Blueprint,lang:crate::lang::Language)->&'static str {
    if clip.skipped_regions>0 || clip.skipped_blocks>0 {
        lang.text("Plano parcial · Ver detalles","Partial plan · See details")
    }else{lang.text("Datos sin copiar · Ver detalles","Uncopied data · See details")}
}

pub struct Sample {
    pub name:String,
    pub clip:Arc<Blueprint>,
    pub thumbnail:crate::thumbnail::Thumbnail,
}
impl Sample {
    fn new(host:&dyn Host,name:String,clip:Blueprint)->Result<Arc<Self>,String> {
        Self::from_clip(host,name,Arc::new(clip))
    }
    fn from_clip(host:&dyn Host,name:String,clip:Arc<Blueprint>)->Result<Arc<Self>,String> {
        let p=Pose::new([0;3],0,false).unwrap();
        let palette=clipboard::resolve_preview(host,&clip,p)?;
        let facts=host.block_states();
        let mut solid=vec![false];
        solid.extend(palette.iter().map(|&state|facts.is_solid_render(state)==Some(true)));
        let thumbnail=crate::thumbnail::Thumbnail::new(&clip,&palette,&solid);
        Ok(Arc::new(Self{name,clip,thumbnail}))
    }
}

#[derive(Default,Debug,Copy,Clone,PartialEq,Eq)]
pub enum Page { Project, #[default] Builds, Guide, Building, Materials, Hud, Controls, Settings, Rendering, Outline }
impl Page {
    pub const NAV:[Self;8]=[Self::Builds,Self::Project,Self::Building,Self::Materials,Self::Guide,Self::Hud,Self::Controls,Self::Settings];
    pub fn label(self,l:Language)->&'static str {
        match self {
            Self::Project=>l.text("Proyecto","Project"), Self::Builds=>"Builds",
            Self::Guide=>l.text("Guía y capas","Guide & layers"),Self::Building=>l.text("Construcción","Building"),
            Self::Materials=>l.text("Materiales","Materials"),Self::Hud=>"HUD",
            Self::Controls=>l.text("Controles","Controls"),Self::Settings=>l.text("Ajustes","Settings"),
            Self::Rendering=>l.text("Renderizado","Rendering"),Self::Outline=>"Smart Outline",
        }
    }
}

#[derive(Debug,Copy,Clone,PartialEq,Eq)]
pub enum Click {
    Coord(usize,i32),Turn(usize,i32),Pick(usize),Fold,ChooseOrder,SetOrder(Order),
    Capture(Shortcut), Bind, ResetKeys, KeySearch, Assign(Shortcut,bool), Scroll(i32),
    Tab(Page), Preference(crate::interface::Edit), DragArea, DragHud, Slider(Range),
    ToggleSmart, SmartSlot(i32), ToggleOrientation, ToggleVisual, ToggleStrict,
    RenderMode, Faces, Frustum, Strength(i32), GizmoSize(i32),
    Outline(crate::outline::Change),
    Guide, Layer(i32), Navigate(i32), MatScope(bool), MatPrev, MatNext, MatSearch,
    MatFilter, MatSort, StopBuild, MatExport, MatReset,
    Close, OpenFolder, Refresh, Parent, Select(usize), Search, Name, Reset,
    Filter(Option<Kind>), Prev, Next, View(i32), Model, Preview, Show, Save,
    Move, Rings, Rotate, Flip, Overlay, Check, Place, Cancel, Confirm, Hide, Paste, Undo, Redo,
}

#[derive(Debug,Copy,Clone,PartialEq,Eq)]
pub enum Range { Menu,Hud,Alpha,Gizmo,Strength,Width,Opacity,Slot,Coord(usize),Turn(usize),Channel(usize,usize),Hex(usize) }
impl Range {
    pub fn limits(self)->(i32,i32,i32){
        match self {
            Self::Menu|Self::Hud|Self::Gizmo=>(60,140,10),
            Self::Alpha=>(0,100,5),
            Self::Strength=>(25,150,5),Self::Width=>(1,5,1),Self::Opacity=>(10,100,10),
            Self::Slot=>(0,9,1),Self::Channel(..)=>(0,255,1),Self::Hex(_)=>(0,0xffffff,1),
            Self::Coord(1)=>(-20_000_000,19_999_999,1),Self::Coord(_)=>(-30_000_000,29_999_999,1),
            Self::Turn(_)=>(-270,270,90),
        }
    }
    pub fn value(self,p:&Panel)->i32{
        match self {
            Self::Menu=>p.prefs.menu.into(),Self::Hud=>p.prefs.hud.into(),
            Self::Alpha=>p.prefs.alpha.into(),
            Self::Gizmo=>p.rendering.gizmo_size as i32,Self::Strength=>p.rendering.strength() as i32,
            Self::Width=>p.rendering.outline.width.into(),Self::Opacity=>p.rendering.outline.opacity.into(),
            Self::Coord(a)=>p.live.map_or(0,|v|v.min[a]),Self::Turn(_)=>0,Self::Slot=>p.smart_slot.into(),
            Self::Channel(i,k)=>((p.rendering.outline.colors[i]>>(16-8*k))&255) as i32,
            Self::Hex(i)=>p.rendering.outline.colors[i] as i32,
        }
    }
    pub fn adjust(self,delta:i32)->Click {
        use crate::{interface::Edit,outline::Change};
        match self {
            Self::Menu=>Click::Preference(Edit::Menu(delta as i8)),Self::Hud=>Click::Preference(Edit::Hud(delta as i8)),
            Self::Alpha=>Click::Preference(Edit::Alpha(delta as i8)),
            Self::Gizmo=>Click::GizmoSize(delta),Self::Strength=>Click::Strength(delta),
            Self::Width=>Click::Outline(Change::Width(delta as i8)),Self::Opacity=>Click::Outline(Change::Opacity(delta as i8)),
            Self::Slot=>Click::SmartSlot(delta),Self::Coord(i)=>Click::Coord(i,delta),Self::Turn(i)=>Click::Turn(i,delta),
            Self::Channel(i,_)|Self::Hex(i)=>Click::Outline(Change::Rgb(i,delta as u32)),
        }
    }
    pub fn format(self,value:i32)->String{
        match self {
            Self::Hex(_)=>format!("#{value:06X}"),Self::Width=>format!("{value} px"),
            Self::Coord(_)|Self::Slot|Self::Channel(..)=>value.to_string(),
            Self::Turn(_)=>format!("{value:+}°"),_=>format!("{value}%"),
        }
    }
    fn apply(self,p:&mut Panel,value:i32){
        let old=self.value(p);
        if value==old {return;}
        let arg=match self {
            Self::Channel(i,k)=>{
                let shift=16-8*k;
                (Self::Hex(i).value(p)&!(255<<shift))|(value<<shift)
            }
            Self::Hex(_)=>value,
            _=>value-old,
        };
        p.queue(self.adjust(arg));
    }
}

#[derive(Clone)]
pub struct LayerSupplies {
    pub y:i32,
    pub rows:Arc<Vec<crate::survival::Material>>,
    pub unverified:usize,
}

#[derive(Default,Clone)]
pub struct Panel {
    pub lang:Language,
    pub page:Page,
    pub prefs:crate::interface::Preferences,
    pub drag:Option<([f32;2],Rect)>,
    pub sliding:Option<(Range,Rect,i32)>,
    pub press_x:f32,
    pub moved:bool,
    pub number:Option<(Range,String)>,
    pub picker:Option<usize>,
    pub folded:bool,
    pub dropdown:bool,
    pub key_query:String,
    pub key_offset:usize,
    pub bindings:Option<Arc<Bindings>>,
    pub capture:Option<Shortcut>,
    pub binding:Option<(Shortcut,String,u32)>,
    pub smart:bool,
    pub smart_slot:u8,
    pub auto:bool,
    pub strict:bool,
    pub visual:bool,
    pub rendering:crate::render::Settings,
    pub survival:bool,
    pub mat_layer:bool,
    pub layer_supplies:Option<LayerSupplies>,
    pub supplies:Arc<Vec<crate::survival::Material>>,
    pub icons:Arc<crate::supplies::Catalog>,
    pub nav_icons:Arc<[Option<mod_api::ItemStack>;Page::NAV.len()]>,
    pub progress:Option<String>,
    pub mat_done:usize,
    pub unverified:usize,
    pub mat_offset:usize,
    pub mat_query:String,
    pub mat_filter:crate::supplies::Filter,
    pub mat_sort:crate::supplies::Order,
    pub mat_stacks:bool,
    pub mat_save:u8,
    pub mat_tick:u8,
    pub bag:Option<Arc<std::collections::BTreeMap<usize,usize>>>,
    pub mat_indices:Option<Arc<Vec<usize>>>,
    pub entries:Arc<Vec<Entry>>,
    pub order:Order,
    pub recent:Arc<Vec<String>>,
    pub counts:Arc<Vec<Option<(usize,crate::Pos)>>>,
    pub indexed:usize,
    pub stats:Option<crate::survival::Progress>,
    pub guidance:String,
    pub busy:bool,
    indices:Arc<Vec<usize>>,
    pub folder:String,
    pub query:String,
    pub filename:String,
    pub filter:Option<Kind>,
    pub offset:usize,
    pub rows:usize,
    pub focus:Option<Click>,
    pub selected:Option<Arc<Sample>>,
    pub current:Option<Arc<Project>>,
    pub preview:Option<Arc<Sample>>,
    pub live:Option<Pose>,
    pub serial:i64,
    pub confirm:Option<Click>,
    pub overlay:bool,
    pub angle:i32,
    pub notice:Option<(String,bool)>,
    pub pose_error:Option<String>,
    pub key_warning:Option<Arc<str>>,
    pub targets:Vec<(Rect,Click)>,
    pub hover:Option<crate::tips::Hover>,
    pub pending:Option<Click>,
}

#[derive(Default)]
pub struct Desk {
    pub open:u8,
    pub folder:String,
    pub panel:Option<Panel>,
}

pub fn inside([x,y,w,h]:Rect,[a,b]:[f32;2])->bool {a>=x && a<x+w && b>=y && b<y+h}
impl Panel {
    pub fn material_rows(&self)->(&[crate::survival::Material],usize) {
        if let Some(layer)=self.layer_supplies.as_ref().filter(|_|self.mat_layer) {
            (&layer.rows,layer.unverified)
        } else {(&self.supplies,self.unverified)}
    }
    pub fn material_count(&self)->usize {
        self.mat_indices.as_ref().map_or_else(||self.material_rows().0.len(),|v|v.len())
    }
    pub fn matches(&self)->&[usize] {&self.indices}
    // Directory entries already have a stable alphabetical order. Sort a
    // filtered index only on input, leaving file identities and ties intact.
    pub(super) fn filter_files(&mut self) {
        self.offset=0;
        self.selected=None;
        let needle=self.query.trim().to_lowercase();
        let indices=Arc::make_mut(&mut self.indices);
        indices.clear();
        indices.extend(self.entries.iter().enumerate().filter_map(|(i,e)|{
            let kind=e.kind==Kind::Folder || self.filter.is_none() || self.filter==Some(e.kind);
            (kind && (needle.is_empty() || e.name.to_lowercase().contains(&needle))).then_some(i)
        }));
        if self.order!=Order::Name {
            indices.sort_by_key(|&i|{
                let e=&self.entries[i];
                if e.kind==Kind::Folder {return (false,0);}
                (true,match self.order {
                    Order::Largest=>u64::MAX-e.bytes,
                    Order::Smallest=>e.bytes,
                    Order::Format=>e.kind as u64,
                    Order::Recent=>self.recent.iter().position(|n|n==&relative(&self.folder,&e.name)).unwrap_or(usize::MAX) as u64,
                    Order::Blocks=>self.counts.get(i).copied().flatten().map_or(u64::MAX,|(count,_)|u64::MAX-count as u64),
                    Order::Name=>0,
                })
            });
        }
    }

    fn scan(&mut self,host:&dyn Host,folder:String)->Result<(),String> {
        let (items,more)=directory(host,&folder)?;
        if self.folder!=folder {self.filter=None;self.query.clear();}
        self.folder=folder;
        self.indexed=0;
        self.counts=Arc::new(vec![None;items.len()]);
        self.entries=Arc::new(items);
        self.filter_files();
        if more {self.notice=Some((self.lang.text("Se muestran las primeras 1024 entradas. Organízalas en subcarpetas.",
            "Showing the first 1024 entries. Organize them in subfolders.").into(),true));}
        Ok(())
    }

    fn reorder(&mut self) {
        let selected=self.selected.take();
        self.filter_files();
        if let Some(sample)=selected && let Some(row)=self.indices.iter().position(|&i|self.entries[i].name==sample.name) {
            let step=self.rows.max(1);
            self.offset=row/step*step;
            self.selected=Some(sample);
        }
        self.targets.clear();
    }
    fn indexing(&self)->bool {
        self.page==Page::Builds && self.order==Order::Blocks && self.indexed<self.entries.len() && self.confirm.is_none()
    }
    // Only on explicit block sort. Drop the decoded plan before the next tick;
    // no scenes, palettes or file bytes are retained by the index.
    fn index_one(&mut self,host:&dyn Host) {
        let i=self.indexed;
        let e=&self.entries[i];
        if e.kind!=Kind::Folder && self.counts[i].is_none() && e.bytes<=crate::format::FILE_MAX as u64 {
            let path=relative(&self.folder,&e.name);
            if let Ok(c)=clipboard::read_plan(host,&path,e.kind==Kind::Lite) {
                Arc::make_mut(&mut self.counts)[i]=Some((c.count,c.span));
            }
        }
        self.indexed+=1;
        if self.indexed==self.entries.len(){self.reorder();}
    }
    fn remember(&mut self,host:&dyn Host,name:&str) {
        let recent=Arc::make_mut(&mut self.recent);
        recent.retain(|s|s!=name);
        recent.insert(0,name.into());
        recent.truncate(32);
        if let Ok(path)=ConfigPath::new("recent-v1.json") && let Ok(bytes)=serde_json::to_vec(recent) {
            let _=host.data_files().write(&path,&bytes);
        }
    }

    pub fn page(&mut self,down:bool) {
        let step=self.rows.max(1);
        let end=self.matches().len().saturating_sub(1)/step*step;
        self.offset=if down {(self.offset+step).min(end)}else{self.offset.saturating_sub(step)};
        self.targets.clear();
    }

    pub fn push(&mut self,c:Option<char>) {
        use Click::*;
        if let Some((_,s))=&mut self.number {
            if let Some(c)=c {
                if !c.is_control() && c!='§' && s.len()<12 {s.push(c);}
            }else{s.pop();}
            self.notice=None;
            return;
        }
        let field=match self.focus {Some(Search)=>&mut self.query,Some(Name)=>&mut self.filename,
            Some(KeySearch)=>&mut self.key_query,Some(MatSearch) if self.page==Page::Materials=>&mut self.mat_query,_=>return};
        match c {
            None=>{field.pop();}
            Some(c) if !c.is_control() && c!='§' && field.chars().count()<48=>field.push(c),
            _=>return,
        }
        if self.focus==Some(Search){self.filter_files();}
        if self.focus==Some(KeySearch){self.key_offset=0;self.hover=None;}
        if self.focus==Some(MatSearch){self.filter_materials();self.mat_save=8;}
        self.targets.clear();
        self.notice=None;
    }

    pub fn blocked(&self,c:Click)->bool {
        use Click::*;
        if let Slider(range)=c {return self.blocked(range.adjust(0));}
        if self.survival && matches!(c,Place|Check|Undo|Redo|Overlay|StopBuild){return true;}
        if !self.survival && matches!(c,Outline(crate::outline::Change::Advance|crate::outline::Change::Focus)){return true;}
        if self.pose_error.is_some() && matches!(c,Place|Check|Guide){return true;}
        self.busy && !matches!(c,Tab(_)|Close|Cancel|Preference(_)|StopBuild|RenderMode|Faces|Frustum|Strength(_)|GizmoSize(_)|Outline(_)|DragArea|DragHud)
    }

    pub fn queue(&mut self,what:Click) {
        use Click::*;
        if self.pending.is_some() || self.blocked(what){return;}
        self.sliding=None;
        self.number=None;
        self.dropdown=false;
        self.hover=None;
        if self.confirm.is_some() && !matches!(what,Cancel|Confirm|Close){return;}
        if !(self.page==Page::Builds && matches!(what,View(_)|Model) && self.selected.is_some()) {
            self.notice=None;
        }
        self.capture=None;
        self.focus=None;
        self.targets.clear();
        match what {
            Pick(i)=>self.picker=(self.picker!=Some(i)).then_some(i),
            Fold=>self.folded=!self.folded,
            SetOrder(order)=>{self.order=order;self.reorder();}
            Capture(action)=>self.capture=Some(action),
            Scroll(n)=>{
                let max=self.key_list().count().saturating_sub(self.rows.max(1));
                self.key_offset=self.key_offset.saturating_add_signed(n as isize).min(max);
                self.focus=Some(KeySearch);
            }
            Assign(action,reset)=>{self.binding=Some(action.assignment(reset));self.pending=Some(Bind);}
            Search|Name|MatSearch|KeySearch=>self.focus=Some(what),
            MatFilter=>{self.mat_filter=self.mat_filter.next();self.filter_materials();self.mat_save=1;}
            MatSort=>{self.mat_sort=self.mat_sort.next();self.filter_materials();self.mat_save=1;}
            MatReset=>{self.mat_query.clear();self.filter_materials();self.mat_save=1;}
            Filter(k)=>{self.filter=k;self.filter_files();}
            Reset=>{self.query.clear();self.filter_files();}
            Prev|Next=>self.page(what==Next),
            View(step)=>self.angle=(self.angle+step).rem_euclid(8),
            Model=>self.angle=(self.angle+1)%8,
            Tab(page)=>{
                self.page=page;
                self.picker=None;
                self.preview=None;
                self.drag=None;
                self.angle=0;
                if page==Page::Materials {self.mat_offset=0;self.mat_tick=0;}
            }
            MatScope(layer)=>{
                if self.page==Page::Materials && (!layer || self.layer_supplies.is_some()) {
                    self.mat_layer=layer;
                    self.filter_materials();
                    self.mat_save=1;
                }
            }
            MatPrev=>self.mat_offset=self.mat_offset.saturating_sub(self.rows.max(1)),
            MatNext=>{
                let next=self.mat_offset+self.rows.max(1);
                if next<self.material_count(){self.mat_offset=next;}
            }
            Place if self.survival=>{},
            Place|Hide if self.live.is_some()=>self.confirm=Some(what),
            Show if self.stats.is_some()=>self.confirm=Some(Show),
            Cancel=>self.confirm=None,
            Confirm if self.confirm.is_none()=>{},
            _=>self.pending=Some(what),
        }
    }

    pub fn drag_to(&mut self,at:[f32;2]) {
        if let Some((range,[x,_,w,_],value))=&mut self.sliding {
            let (min,max,step)=range.limits();
            let dx=at[0]-self.press_x;
            if dx.abs()>=1. {self.moved=true;}
            if matches!(range,Range::Coord(_)|Range::Turn(_)){
                let initial=if let Range::Coord(a)=*range {self.live.map_or(0,|v|v.min[a])}else{0};
                *value=(initial+(dx/(if step==90 {14.}else{3.})).round() as i32*step).clamp(min,max);
            }else if !matches!(range,Range::Hex(_)) && self.moved {
                let t=((at[0]-*x)/w.max(1.)).clamp(0.,1.);
                *value=min+(t*(max-min) as f32).round() as i32;
            }
        }
        if let Some((grab,area))=self.drag {
            self.prefs.corner=4;
            self.prefs.position=std::array::from_fn(|i|((at[i]-grab[i]-area[i])*100./area[i+2].max(1.)).round().clamp(0.,100.) as u8);
        }
    }
    pub fn release_slider(&mut self,at:[f32;2]){
        self.drag_to(at);
        if let Some((range,_,value))=self.sliding.take(){
            if !self.moved || matches!(range,Range::Hex(_)){self.number=Some((range,String::new()));}
            else {range.apply(self,value);}
        }
    }
    pub fn click(&mut self,at:[f32;2]) {
        use Click::*;
        self.number=None;
        if self.dropdown {
            let pick=self.targets.iter().find(|(r,c)|matches!(c,SetOrder(_)) && inside(*r,at)).copied();
            self.dropdown=false;
            self.targets.clear();
            if let Some((_,c))=pick{self.queue(c);}
            return;
        }
        if let Some((rect,what))=self.targets.iter().rev().find(|(r,_)|inside(*r,at)).copied() {
            if what==ChooseOrder && !self.blocked(what) {self.dropdown=true;self.hover=None;}
            else if let Slider(range)=what {
                if self.pending.is_none() && !self.blocked(what) {
                    self.hover=None;
                    self.focus=None;
                    self.capture=None;
                    self.press_x=at[0];self.moved=false;
                    self.sliding=Some((range,rect,range.value(self)));
                    self.drag_to(at);
                }
            }else if matches!(what,DragArea|DragHud) && self.pending.is_none() {
                let target=|c|self.targets.iter().find(|(_,v)|*v==c).map(|v|v.0);
                if let (Some([x,y,w,h]),Some([_,_,a,b]))=(target(DragArea),target(DragHud)) {
                    let grab=if what==DragHud {[at[0]-rect[0],at[1]-rect[1]]}else{[a/2.,b/2.]};
                    self.drag=Some((grab,[x,y,w-a,h-b]));
                    self.drag_to(at);
                }
            }else {self.queue(what);}
        } else {self.focus=None;}
    }

    pub fn shortcut(&self,action:Shortcut)->String {
        self.bindings.as_ref().map_or_else(||"–".into(),|b|b.label_for(action,self.lang))
    }
    pub fn key_list(&self)->impl Iterator<Item=Shortcut>+'_ {
        let q=self.key_query.to_lowercase();
        crate::shortcuts::inventory().filter(move |&(a,id)|q.is_empty() || id.contains(&q)
            || a.title(self.lang).to_lowercase().contains(&q) || self.shortcut(a).to_lowercase().contains(&q)).map(|(a,_)|a)
    }
    fn read_keys(&mut self,host:&dyn ClientHost) {
        let bindings=Bindings::read(host);
        self.key_warning=bindings.warning(self.lang).map(Arc::from);
        self.bindings=Some(Arc::new(bindings));
    }
    pub fn key_event(&mut self,key:&str,bits:u32,repeat:bool)->bool {
        let Some(action)=self.capture else{return self.key(key)};
        if key=="key.keyboard.escape" {self.capture=None;return true;}
        if repeat || [".shift",".control",".alt",".win",".super"].iter().any(|v|key.ends_with(v)){return true;}
        self.binding=Some((action,key.into(),bits));
        self.queue(Click::Bind);
        true
    }
    pub fn key(&mut self,key:&str)->bool {
        use Click::*;
        if self.dropdown {
            if key=="key.keyboard.escape" {self.dropdown=false;self.targets.clear();}
            return true;
        }
        if self.number.is_some(){
            match key {
                "key.keyboard.escape"=>{self.number=None;self.notice=None;}
                "key.keyboard.backspace"=>self.push(None),
                "key.keyboard.enter"|"key.keyboard.keypad.enter"=>{
                    if let Some((range,s))=self.number.take(){
                        let n=if matches!(range,Range::Hex(_)){
                            let raw=s.strip_prefix('#').unwrap_or(&s);
                            if raw.len()==6 && raw.bytes().all(|c|c.is_ascii_hexdigit()) {i32::from_str_radix(raw,16).ok()}else{None}
                        }else{s.parse::<i32>().ok()};
                        let (min,max,_)=range.limits();
                        if let Some(v)=n.filter(|v|(min..=max).contains(v) && (!matches!(range,Range::Turn(_)) || v%90==0)){
                            self.notice=None;
                            range.apply(self,v);
                        }else{
                            self.number=Some((range,s));
                            self.notice=Some((format!("{} · {} … {}",self.lang.text("Valor inválido","Invalid value"),range.format(min),range.format(max)),true));
                        }
                    }
                }
                _=>{}
            }
            return true;
        }
        match key {
            "key.keyboard.escape" if self.picker.is_some()=>self.picker=None,
            "key.keyboard.escape" if self.confirm.is_some()=>self.queue(Cancel),
            _ if self.confirm.is_some()=>{},
            "key.keyboard.escape" if self.preview.is_some()=>self.queue(Tab(Page::Project)),
            "key.keyboard.escape" if self.prefs.remember && Page::NAV.contains(&self.page)=>return false,
            "key.keyboard.escape" if self.page!=Page::Project=>self.queue(Tab(match self.page {
                Page::Rendering|Page::Outline=>Page::Guide,_=>Page::Project,
            })),
            "key.keyboard.escape"=>return false,
            "key.keyboard.backspace" if self.page==Page::Controls=>self.push(None),
            "key.keyboard.tab" if self.page==Page::Controls=>self.queue(KeySearch),
            "key.keyboard.page.up" if self.page==Page::Controls=>self.queue(Scroll(-(self.rows as i32))),
            "key.keyboard.page.down" if self.page==Page::Controls=>self.queue(Scroll(self.rows as i32)),
            "key.keyboard.tab" if self.page==Page::Materials=>self.queue(MatSearch),
            "key.keyboard.backspace" if self.page==Page::Materials=>self.push(None),
            "key.keyboard.page.down"|"key.keyboard.right" if self.page==Page::Materials=>self.queue(MatNext),
            "key.keyboard.page.up"|"key.keyboard.left" if self.page==Page::Materials=>self.queue(MatPrev),
            _ if self.page==Page::Materials=>{},
            _ if !matches!(self.page,Page::Project|Page::Builds)=>{},
            "key.keyboard.backspace"=>self.push(None),
            "key.keyboard.enter"|"key.keyboard.keypad.enter" if self.confirm.is_none()=>{
                if self.focus==Some(Name){self.queue(Save);}
                else if self.page==Page::Builds {
                    if self.selected.is_some(){self.queue(Show);}
                    else if let Some(&i)=self.matches().get(self.offset){self.queue(Select(i));}
                }
            }
            "key.keyboard.page.down" if self.page==Page::Builds=>self.queue(Next),
            "key.keyboard.page.up" if self.page==Page::Builds=>self.queue(Prev),
            "key.keyboard.tab"=>self.queue(if self.page==Page::Project {Name}else{Search}),
            "key.keyboard.left"=>self.queue(View(-1)),
            "key.keyboard.right"=>self.queue(View(1)),
            _=>{}
        }
        true
    }
}

impl FinterLab {
    fn snapshot(&self,host:&dyn ClientHost,ui:&mut Panel)->Result<(),String> {
        ui.read_keys(host);
        let in_survival=crate::guide::mode(host)==Some(mod_api::GameMode::Survival);
        if in_survival {ui.load_preferences(host);}
        let (copy,name,p,serial,oriented)={
            let mut state=self.state();
            state.lang=ui.lang;
            ui.prefs=state.prefs;
            ui.rendering=state.rendering;
            ui.smart=state.smart.enabled;
            ui.smart_slot=state.smart.slot;
            ui.auto=state.smart.auto;
            ui.strict=state.smart.strict;
            ui.visual=state.smart.visual;
            if let Some(mode)=state.mode {
                ui.rendering.solid=state.rendering.solid_for(mode,state.guide.is_some());
            }
            ui.survival=in_survival;
            ui.overlay=state.overlay();
            ui.busy=state.build.is_some();
            let oriented=state.guide.as_ref().map(|g|{
                ui.stats=Some(g.total);
                let label=g.layer_name(ui.lang);
                let p=g.current();
                ui.progress=Some(format!("{label} · {}/{}",p.done,p.total));
                g.view.clip.clone()
            });
            let active=state.mode.is_some() && state.mode!=Some(Mode::Selection);
            let pose=if active {state.scene.and_then(|s|s.pose())} else {None};
            ui.pose_error=pose.and_then(|p|state.preview.as_ref().filter(|v|v.matches(p)))
                .and_then(|v|v.error.clone()).map(|e|ui.lang.diagnostic(e));
            (state.active().cloned(),state.clip_name.clone(),pose,state.serial,oriented)
        };
        ui.live=p;
        ui.serial=serial;
        // A ring click may be followed by opening the menu before the next
        // world frame. Never offer confirmation for an unvalidated tilt.
        if let (Some(pose),Some(clip),None)=(p,&copy,&oriented)
            && (pose.turn!=0 || pose.mirrored) && ui.pose_error.is_none()
            && !self.state().preview.as_ref().is_some_and(|v|v.matches(pose)) {
            ui.pose_error=clipboard::resolve_preview(host,clip,pose).err().map(|e|ui.lang.diagnostic(e));
        }
        let identity=Pose::new([0;3],0,false).ok_or("Invalid origin")?;
        ui.current=if let Some(clip)=oriented {
            let name=if copy.is_none() {ui.lang.text("Arco de prueba","Test arch").to_owned()}else{name};
            Some(Arc::new(Project{name,clip,pose:identity}))
        } else {copy.map(|clip|Arc::new(Project{name,clip,pose:p.unwrap_or(identity)}))};
        Ok(())
    }

    // Return true only for an action that should dismiss this screen.
    fn run_button(&self,host:&mut dyn ClientHost,ui:&mut Panel,button:Click)->Result<bool,String> {
        use Click::*;
        let button=match (button,ui.confirm.take()) {
            (Confirm,Some(Place))=>Confirm,
            (Confirm,Some(action @ (Show|Hide)))=>action,
            (Confirm,_)=>return Ok(false),
            (other,_)=>other,
        };
        if !matches!(button,Close|Preference(_)|StopBuild|RenderMode|Faces|Frustum|Strength(_)|GizmoSize(_)|Outline(_)) {
            let state=self.state();
            if state.build.is_some(){return Err(state.busy().into());}
        }
        match button {
            Close=>return Ok(true),
            Bind|ResetKeys=>{
                let capture=if button==Bind {
                    let Some(next)=ui.binding.take() else {return Ok(false);};Some(next)
                }else{None};
                let result=Bindings::rebind(host,capture,ui.lang);
                ui.read_keys(host);
                result?;
            }
            Preference(edit)=>{
                let previous=self.state().prefs;
                let mut next=ui.prefs;
                next.change(edit);
                ui.prefs=next.save(host,previous);
                ui.lang=crate::language(host);
                ui.read_keys(host);
                let mut state=self.state();
                state.prefs=ui.prefs;state.lang=ui.lang;
                if ui.prefs!=next {return Err(ui.lang.text("No se pudo guardar el ajuste.","Could not save setting.").into());}
            }
            StopBuild=>{let message=self.cancel_build(host)?;ui.notice=Some((message,false));}
            MatExport if ui.page==Page::Materials=>ui.export_materials(host)?,
            Outline(change) if matches!(ui.page,Page::Guide|Page::Outline|Page::Rendering)=>{
                let result=self.change_outline(host,ui.survival,change);
                ui.rendering.outline=self.state().rendering.outline;
                result?;
            }
            ToggleSmart if ui.survival=>{
                ui.smart=self.toggle_smart(host)?;
                ui.notice=Some((if ui.smart {ui.lang.text("Colocación asistida activada","Smart Placement on")}
                    else {ui.lang.text("Colocación asistida desactivada","Smart Placement off")}.into(),false));
            }
            ToggleOrientation|ToggleVisual|ToggleStrict if ui.page==Page::Building && ui.survival=>{
                let setting=|ui:&Panel|match button {
                    ToggleOrientation=>(crate::smart::AUTO,ui.auto),
                    ToggleStrict=>(crate::smart::STRICT,ui.strict),
                    _=>(crate::smart::VISUAL,ui.visual),
                };
                let (key,old)=setting(ui);
                let value=!old;
                host.set_setting(ID,key,if value {"true"}else{"false"});
                self.read_smart(host);
                let st=self.state();
                ui.auto=st.smart.auto;
                ui.strict=st.smart.strict;
                ui.visual=st.smart.visual;
                if setting(ui).1!=value {
                    return Err(ui.lang.text("No se pudo guardar el ajuste.","Could not save setting.").into());
                }
                ui.notice=None;
            }
            SmartSlot(delta) if ui.page==Page::Building && ui.survival=>{
                let slot=(i32::from(self.state().smart.slot)+delta).clamp(0,9) as u8;
                host.set_setting(ID,crate::smart::SLOT,&slot.to_string());
                self.read_smart(host);
                ui.smart_slot=self.state().smart.slot;
                if ui.smart_slot!=slot {return Err(ui.lang.text("No se pudo guardar el ajuste.","Could not save setting.").into());}
            }
            RenderMode|Faces|Frustum|Strength(_)|GizmoSize(_) if ui.page==Page::Rendering=>{
                let current=ui.rendering;
                let (key,value)=match button {
                    RenderMode=>("render_mode",u8::from(current.solid).to_string()),
                    Faces=>("face_culling",(!current.faces).to_string()),
                    Frustum=>("frustum_culling",(!current.frustum).to_string()),
                    GizmoSize(delta)=>("gizmo_size",(current.gizmo_size as i32+delta).clamp(60,140).to_string()),
                    Strength(delta) if !current.solid=>("ghost_strength",
                        (current.strength() as i32+delta).clamp(25,150).to_string()),
                    _=>return Ok(false),
                };
                host.set_setting(ID,key,&value);
                let settings=crate::render::Settings::read(host);
                let saved=match button {
                    RenderMode=>settings.solid!=current.solid,
                    Faces=>settings.faces!=current.faces,
                    Frustum=>settings.frustum!=current.frustum,
                    GizmoSize(_)=>settings.gizmo_size.to_string()==value,
                    _=>settings.strength().to_string()==value,
                };
                if !saved {return Err(ui.lang.text("No se pudo guardar el ajuste.","Could not save setting.").into());}
                self.state().apply_rendering(settings,button==RenderMode);
                ui.rendering=settings;
                if button!=RenderMode {ui.rendering.solid=current.solid;}
            }
            OpenFolder=>{
                if !host.open_folder(ClientFolder::Data){return Err(format!("{} {ROOT}",ui.lang.text("Abre la carpeta","Open folder")));}
                if ui.page==Page::Project {ui.page=Page::Builds;}
                ui.notice=Some((ui.lang.text("Añade tus archivos y pulsa Actualizar.","Add files and press Refresh.").into(),false));
            }
            Refresh=>ui.scan(host,ui.folder.clone())?,
            Parent=>{
                let parent=ui.folder.rsplit_once('/').map_or("",|v|v.0).to_string();
                ui.scan(host,parent)?;
            }
            Preview=>{
                let plan=ui.current.as_ref().ok_or(ui.lang.text("Falta el plano.","Missing plan."))?;
                let clip=if plan.pose.turn==0 && !plan.pose.mirrored {plan.clip.clone()}
                    else {Arc::new(clipboard::oriented(host,&plan.clip,plan.pose)?)};
                ui.preview=Some(Sample::from_clip(host,plan.name.clone(),clip)?);
                ui.angle=0;
            }
            Select(index)=>{
                let entry=ui.entries.get(index).ok_or(ui.lang.text("Actualiza la lista.","Refresh the list."))?;
                let path=child(&ui.folder,&entry.name)?;
                if entry.kind==Kind::Folder {ui.scan(host,path.as_str().to_owned())?;}
                else {
                    ui.selected=None;
                    let clip=clipboard::read_plan(host,path.as_str(),entry.kind==Kind::Lite)?;
                    Arc::make_mut(&mut ui.counts)[index]=Some((clip.count,clip.span));
                    let note=if clip.ignored>0 {report_title(&clip,ui.lang).to_owned()}else{clip.cargo_notice(ui.lang)};
                    ui.notice=(!note.is_empty()).then_some((note,clip.ignored+clip.skipped_blocks+clip.adjusted_states+clip.skipped_regions>0));
                    ui.selected=Some(Sample::new(host,entry.name.clone(),clip)?);
                    ui.angle=0;
                }
            }
            Show=>{
                let chosen=ui.selected.as_ref().ok_or(ui.lang.text("Selecciona un plano.","Select a plan."))?;
                let path=relative(&ui.folder,&chosen.name);
                if self.state().serial!=ui.serial {return Err(ui.lang.text("El plano cambió.","Plan changed.").into());}
                self.desk().folder=ui.folder.clone();
                self.show_clip(chosen.clip.clone(),path.clone());
                ui.remember(host,&path);
                return Ok(true);
            }
            Save=>{
                let plan=ui.current.as_ref().ok_or(ui.lang.text("Primero copia o carga un plano.","Copy or load a plan first."))?;
                let dest=destination(&ui.folder,&ui.filename)?;
                let fs=host.data_files();
                if fs.stat(&dest).map_err(|e|e.to_string())?.is_some(){
                    return Err(ui.lang.text("Ya existe. Elige otro nombre.","Already exists. Choose another name.").into());
                }
                clipboard::write_schem(host,&dest,&plan.clip,plan.pose)?;
                ui.filename.clear();
                ui.query.clear();ui.filter=None;
                ui.scan(host,ui.folder.clone())?;
                ui.page=Page::Builds;
                ui.notice=Some((format!("{} · {}",ui.lang.text("Guardado","Saved"),dest.as_str()),false));
            }
            Overlay=>{
                let mut state=self.state();
                if state.serial!=ui.serial || ui.live.is_none(){return Err(ui.lang.text("La vista cambió. Revisa el plano.","The view changed. Check the plan.").into());}
                let note=state.command(Action::Overlay(!ui.overlay));
                ui.overlay=state.overlay();
                ui.serial=state.serial;
                ui.notice=Some((note,ui.overlay));
            }
            Move|Rings|Rotate|Flip|Hide|Coord(..)|Turn(..)=>{
                let action=match button {
                    Move=>Action::Show(Mode::All),Rings=>Action::Show(Mode::Rings(None)),
                    Rotate=>Action::Rotate(1),Flip=>Action::Flip(0),
                    Coord(axis,n)=>Action::Move(axis,n),
                    Turn(axis,n)=>Action::Turn(axis,(n/90).rem_euclid(4) as u8),
                    _=>Action::Clear,
                };
                let mut state=self.state();
                if state.serial!=ui.serial || ui.live.is_none(){return Err(ui.lang.text("La vista cambió. Abre la biblioteca otra vez.","The view changed. Reopen the library.").into());}
                state.command(action);
                return Ok(true);
            }
            Paste=>{self.library(host,Tool::Paste)?;return Ok(true);}
            Guide|Layer(_)|Navigate(_)=>{
                if !ui.survival || ui.live.is_none() || self.state().serial!=ui.serial {
                    return Err(ui.lang.text("Revisa de nuevo el plano en supervivencia.","Check the plan again in survival.").into());
                }
                if let Layer(dir)=button {self.state().layer(dir)?;}
                else if let Navigate(dir)=button {self.state().navigate(dir)?;}
                else {self.start_guide(host,Operation::Check)?;}
                return Ok(true);
            }
            Confirm|Check|Undo|Redo=>{
                if button==Confirm && ui.live.is_none() {return Ok(false);}
                if matches!(button,Check|Confirm) && self.state().serial!=ui.serial {
                    return Err(ui.lang.text("El plano cambió. Revisa la vista previa.","The plan changed. Check the preview.").into());
                }
                self.request(host,match button {
                    Check=>Operation::Check,Undo=>Operation::Undo,Redo=>Operation::Redo,_=>Operation::Place
                })?;
                return Ok(true);
            }
            _=>{}
        }
        Ok(false)
    }

    pub fn desk(&self)->std::sync::MutexGuard<'_,Desk> {
        self.menu.lock().unwrap_or_else(|e|e.into_inner())
    }

    pub fn tick_library(&self,host:&mut dyn ClientHost) {
        let (opening,visible)={
            let desk=self.desk();
            (desk.open>0,desk.panel.is_some())
        };
        if !opening && !visible {return;}
        if opening {
            let lang=crate::language(host);
            if !host.client_session().client_server().is_some_and(|s|s.integrated_local){
                self.desk().open=0;
                let _=host.chat_line(crate::line(lang.text("Abre un mundo local de un jugador.","Open a local single-player world.").into()));
                return;
            }
            if !host.mod_screen_open(ID) {
                let done={let mut d=self.desk();d.open=d.open.saturating_sub(1);d.open==0};
                if done {let _=host.chat_line(crate::line(lang.text("Cierra el menú actual y pulsa F8.","Close the current menu and press F8.").into()));}
                return;
            }
            let mut ui=Panel{lang,..Panel::default()};
            // Resolve once per opening, independently of the material ledger.
            ui.nav_icons=Arc::new(["bookshelf","map","bricks","chest","compass","spyglass","lever","comparator"]
                .map(|id|mod_api::Identifier::parse(&format!("minecraft:{id}")).ok()
                    .and_then(|name|host.item_key(&name)).map(mod_api::ItemStack::of)));
            let fs=host.data_files();
            if let Ok(path)=ConfigPath::new("recent-v1.json") && matches!(fs.stat(&path),Ok(Some(s)) if s.len<=160_000)
                && let Ok(bytes)=fs.read(&path) && let Ok(mut list)=serde_json::from_slice::<Vec<String>>(&bytes) {
                list.truncate(32);
                ui.recent=Arc::new(list);
            }
            let folder=self.desk().folder.clone();
            if let Err(e)=ui.scan(host,folder.clone()) {
                if !folder.is_empty(){let _=ui.scan(host,String::new());}
                ui.notice=Some((lang.diagnostic(e),true));
            }
            if let Err(e)=self.snapshot(host,&mut ui){ui.notice=Some((lang.diagnostic(e),true));}
            ui.page=ui.prefs.start();
            let mut d=self.desk();d.open=0;d.panel=Some(ui);
            return;
        }
        let closed=host.mod_screen()!=Some(ID);
        let mut ui={
            let mut d=self.desk();
            if !closed && d.panel.as_ref().is_some_and(|p|!p.indexing() && p.page!=Page::Materials && p.mat_save==0 && p.pending.is_none()){return;}
            let Some(ui)=d.panel.take() else{return};
            ui
        };
        if ui.mat_save>0 {
            ui.mat_save-=1;
            if closed || ui.pending.is_some() || ui.mat_save==0 {ui.save_preferences(host);}
        }
        if ui.prefs.remember && (closed || ui.pending.is_some()) {
            let main=if matches!(ui.page,Page::Rendering|Page::Outline){Page::Guide}else{ui.page};
            if let Some(i)=Page::NAV.iter().position(|&p|p==main) && i!=ui.prefs.last as usize {
                host.set_setting(ID,"ui_last",&i.to_string());
                ui.prefs.last=i as u8;
                self.state().prefs.last=i as u8;
            }
        }
        if closed {return;}
        if ui.indexing() && ui.pending.is_none(){ui.index_one(host);}
        if ui.page==Page::Materials {self.refresh_materials(host,&mut ui);}
        if let Some(button)=ui.pending.take() {
            match self.run_button(host,&mut ui,button) {
                Ok(true)=>{host.mod_screen_close(ID);return;}
                Ok(false)=>{},
                Err(e)=>ui.notice=Some((ui.lang.diagnostic(e),true)),
            }
        }
        let mut d=self.desk();d.folder=ui.folder.clone();d.panel=Some(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Prefs {
        enabled:std::cell::Cell<bool>,
        slot:std::cell::Cell<u8>,
        auto:std::cell::Cell<Option<bool>>,
        strict:std::cell::Cell<Option<bool>>,
        visual:std::cell::Cell<Option<bool>>,
        refuse:bool,
    }
    impl mod_api::Host for Prefs {}
    mod_api::impl_host_areas!(Prefs,except(config));
    impl mod_api::ClientHost for Prefs {}
    mod_api::impl_client_host_areas!(Prefs,except(config));
    impl mod_api::prelude::ConfigHost for Prefs {
        fn set_setting(&self,id:&str,key:&str,value:&str){
            assert_eq!(id,ID);
            if self.refuse {return;}
            match key {
                "smart_placement"=>self.enabled.set(value.parse().unwrap()),
                "smart_slot"=>self.slot.set(value.parse().unwrap()),
                "smart_orientation"=>self.auto.set(Some(value.parse().unwrap())),
                "smart_strict"=>self.strict.set(Some(value.parse().unwrap())),
                "smart_visual"=>self.visual.set(Some(value.parse().unwrap())),
                _=>panic!("unexpected preference"),
            }
        }
    }
    impl mod_api::prelude::ConfigClientHost for Prefs {
        fn setting_bool(&self,key:&str)->Option<bool>{
            match key {
                "smart_placement"=>Some(self.enabled.get()),
                "smart_orientation"=>self.auto.get(),
                "smart_strict"=>self.strict.get(),
                "smart_visual"=>self.visual.get(),
                _=>None,
            }
        }
        fn setting_f64(&self,key:&str)->Option<f64>{
            (key=="smart_slot").then(||f64::from(self.slot.get()))
        }
    }
    #[test]
    fn orientation_preferences_survive_reconnect_independently_of_refill_and_activation(){
        let app=FinterLab::default();
        let mut host=Prefs::default();
        host.enabled.set(true);
        host.slot.set(3);
        assert!(app.read_smart(&host));
        let mut ui=Panel{survival:true,page:Page::Building,auto:true,visual:true,..Default::default()};
        assert!(app.state().smart.auto);
        assert!(app.state().smart.visual);
        assert!(!app.state().smart.strict);
        app.run_button(&mut host,&mut ui,Click::ToggleStrict).unwrap();
        assert!(ui.strict);
        for (click,auto,visual) in [(Click::ToggleVisual,true,false),(Click::ToggleOrientation,false,false),
            (Click::ToggleVisual,false,true)] {
            app.run_button(&mut host,&mut ui,click).unwrap();
            assert_eq!((ui.auto,ui.visual),(auto,visual));
            app.state().leave_world();
            let fresh=FinterLab::default();
            assert!(fresh.read_smart(&host));
            let st=fresh.state();
            assert!(st.smart.strict);
            assert_eq!((st.smart.auto,st.smart.visual,st.smart.slot),(auto,visual,3));
        }
        host.refuse=true;
        assert!(app.run_button(&mut host,&mut ui,Click::ToggleOrientation).is_err());
        assert!(!ui.auto && ui.visual);
    }
    #[test]
    fn f8_toggles_with_a_key_conflict_and_restores_slot_preferences(){
        let app=FinterLab::default();
        let mut host=Prefs::default();
        host.slot.set(9);
        assert!(!app.read_smart(&host));
        let mut ui=Panel{survival:true,key_warning:Some("K conflict".into()),..Default::default()};
        ui.queue(Click::ToggleSmart);
        let click=ui.pending.take().unwrap();
        assert!(!app.run_button(&mut host,&mut ui,click).unwrap());
        assert!(ui.smart && app.state().smart.enabled);
        ui.queue(Click::Tab(Page::Building));
        app.run_button(&mut host,&mut ui,Click::SmartSlot(-1)).unwrap();
        assert_eq!(ui.smart_slot,8);
        let restored=FinterLab::default();
        assert!(restored.read_smart(&host));
        assert_eq!(restored.state().smart.slot,8);
        // Keyboard path and both F8 buttons share the same persisted state.
        assert!(!restored.toggle_smart(&mut host).unwrap());
        restored.run_button(&mut host,&mut ui,Click::ToggleSmart).unwrap();
        assert!(ui.smart && restored.state().smart.enabled);
        host.refuse=true;
        assert!(restored.run_button(&mut host,&mut ui,Click::ToggleSmart).is_err());
        assert!(ui.smart && restored.state().smart.enabled);
    }
    #[test]
    fn material_search_is_cached_separate_from_files_and_resets_paging(){
        use Click::*;
        let mut p=Panel{survival:true,page:Page::Materials,query:"casa".into(),mat_offset:50,..Default::default()};
        p.supplies=Arc::new([("oak_log",Some(2)),("dark_oak_log",Some(0)),("glass",None)].map(|(name,have)|
            crate::survival::Material{id:format!("minecraft:{name}"),total:2,placed:0,need:2,have}).to_vec());
        p.queue(MatSearch);
        for c in "OAK LOG".chars(){p.push(Some(c));}
        assert_eq!(p.mat_offset,0);
        assert_eq!(p.material_count(),2);
        p.queue(MatFilter);
        assert_eq!(p.mat_indices.as_ref().unwrap().as_slice(),[1]);
        p.queue(MatNext);
        assert_eq!(p.mat_offset,0);
        assert_eq!(p.query,"casa");
        p.queue(MatSearch);
        p.key("key.keyboard.backspace");
        assert_eq!(p.mat_query,"OAK LO");
    }
    #[test]
    fn names_allow_spaces_unicode_and_folders_but_cannot_escape() {
        assert_eq!(destination("Casas"," Cabaña del sur.SCHEM ").unwrap().as_str(),"Casas/Cabaña del sur.schem");
        for bad in ["",".","..","../piedra",r"a\b","CON","x:","a.litematic",".schem","a*","?"] {
            assert!(destination("Casas",bad).is_err(),"{bad}");
        }
        assert_eq!(Kind::of("castillo.v2.LITEMATIC"),Some(Kind::Lite));
        assert_eq!(Kind::of("slot-1.schem"),Some(Kind::Schem));
        assert_eq!(Kind::of("foo.SCHEMATIC"),Some(Kind::Schem));
        for other in ["x.schem.old","x.txt","schem"]{assert_eq!(Kind::of(other),None);}
    }
    #[test]
    fn search_filters_paging_and_unicode_edits_preserve_entry_identity() {
        let mut p=Panel::default();
        p.page=Page::Builds;
        p.rows=2;
        p.entries=Arc::new(["Río","Casa.SCHEM","Bote.schem","Casa Azul.litematic","CASA 2.schem"]
            .into_iter().map(|name|Entry{name:name.to_owned(),kind:Kind::of(name).unwrap_or(Kind::Folder),bytes:0}).collect());
        p.filter_files();
        p.queue(Click::Next);p.queue(Click::Next);p.queue(Click::Next);
        assert_eq!(p.offset,4);
        p.queue(Click::Filter(Some(Kind::Lite)));
        assert_eq!(p.offset,0);assert_eq!(p.matches(),vec![0,3]);
        p.queue(Click::Search);
        for c in "casá".chars(){p.push(Some(c));}
        assert!(p.matches().is_empty());
        p.key("key.keyboard.backspace");p.push(Some('a'));
        assert_eq!(p.matches(),vec![3]);
        p.key("key.keyboard.enter");
        assert_eq!(p.pending,Some(Click::Select(3)));
    }
    #[test]
    fn library_language_follows_applied_english_locales_and_defaults_to_spanish(){
        for code in ["en_US","EN-gb","en"]{
            assert_eq!(Order::Format.label(Language::from_code(Some(code))),"Type");
        }
        for code in [None,Some("es_cl"),Some("fr_fr"),Some("english")]{
            assert_eq!(Order::Format.label(Language::from_code(code)),"Tipo");
        }
    }
    #[test]
    fn ordering_is_stable_across_search_pages_and_clicks(){
        let mut p=Panel::default();
        p.page=Page::Builds;
        p.entries=Arc::new([("Carpeta",0),("A.litematic",17),("B.schem",5),("C.schem",17)]
            .map(|(name,bytes)|Entry{name:name.into(),bytes,kind:Kind::of(name).unwrap_or(Kind::Folder)}).to_vec());
        p.filter_files();
        let original=p.clone();
        p.offset=2;
        p.queue(Click::SetOrder(Order::Largest));
        assert_eq!(p.matches(),[0,1,3,2]);
        assert_eq!(p.offset,0);
        assert_eq!(original.matches(),[0,1,2,3]);
        p.queue(Click::SetOrder(Order::Smallest));
        assert_eq!(p.matches(),[0,2,1,3]);
        p.queue(Click::SetOrder(Order::Format));
        assert_eq!(p.matches(),[0,2,3,1]);
        p.queue(Click::SetOrder(Order::Recent));
        assert_eq!(p.matches(),original.matches());
        p.queue(Click::SetOrder(Order::Blocks));p.queue(Click::SetOrder(Order::Name));
        p.queue(Click::SetOrder(Order::Largest));
        p.queue(Click::Search);
        for c in "schem".chars(){p.push(Some(c));}
        assert_eq!(p.matches(),[3,2]);
        p.key("key.keyboard.enter");
        assert_eq!(p.pending,Some(Click::Select(3)));
    }
    #[test]
    fn classic_builds_recent_respects_folder_and_counts_keep_file_identity(){
        let mut p=Panel{folder:"A".into(),recent:Arc::new(vec!["B/a.schem".into(),"A/b.litematic".into()]),..Default::default()};
        p.entries=Arc::new(["a.schem","b.litematic","c.schem"].map(|name|
            Entry{name:name.into(),kind:Kind::of(name).unwrap(),bytes:1}).to_vec());
        p.counts=Arc::new(vec![Some((23,[5,3,2])),None,Some((300_000,[100,30,100]))]);
        p.order=Order::Recent;p.reorder();
        assert_eq!(p.matches(),[1,0,2]);
        p.order=Order::Blocks;p.reorder();
        assert_eq!(p.matches(),[2,0,1]);
        p.queue(Click::Filter(Some(Kind::Schem)));
        assert_eq!(p.matches(),[2,0]);
        p.queue(Click::Select(p.matches()[0]));
        assert_eq!(p.pending,Some(Click::Select(2)));
    }

    #[test]
    fn explicit_second_click_is_needed_and_escape_cancels() {
        let mut p=Panel::default();
        p.queue(Click::Confirm);assert!(p.pending.is_none());
        p.page=Page::Building;p.live=Pose::new([1,2,3],0,false);
        p.queue(Click::Place);
        assert!(p.confirm.is_some() && p.pending.is_none());
        p.key("key.keyboard.enter");
        assert!(p.pending.is_none());
        p.queue(Click::Undo);assert!(p.pending.is_none());
        assert!(p.key("key.keyboard.escape"));assert!(p.confirm.is_none());
        p.queue(Click::Place);p.queue(Click::Confirm);
        p.queue(Click::Confirm);p.queue(Click::Place);
        assert_eq!(p.pending,Some(Click::Confirm));
    }
}
