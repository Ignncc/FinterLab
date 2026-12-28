//! Smart Outline: palette-local edges, section membership and a transient line batch.
use crate::{blueprint::Blueprint,lang::Language,scene::Pos,sections::{Camera,Geometry,Grid,Mapping},
    survival::{Mark,View}};
use mod_api::{ClientHost,SettingSpec,StateCollision,WorldDepth,WorldLine};
use std::collections::HashMap;

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Display { #[default] Hologram, Outline, Combined }
impl Display {
    pub fn models(self)->bool {self!=Self::Outline}
    pub fn outlines(self)->bool {self!=Self::Hologram}
    pub fn label(self,lang:Language)->&'static str {
        match self {
            Self::Hologram=>lang.text("Holograma","Hologram"),
            Self::Outline=>"Outline",
            Self::Combined=>lang.text("Combinado","Combined"),
        }
    }
}

const COLORS:[u32;3]=[0x4295ff,0xf5c542,0xef4444];
const SWATCHES:[u32;10]=[COLORS[0],COLORS[1],COLORS[2],0x36dfbd,0xff8c42,0xdf79ff,0xff75ac,0x84ef5a,0x60eaff,0xffffff];
const RGB:[&str;3]=["outline_pending","outline_direction","outline_material"];
const FLAGS:[&str;4]=["outline_xray","outline_errors","outline_focus","outline_advance"];
const MODES:[&str;2]=["outline_creative","outline_survival"];

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Options {
    pub(crate) modes:[Display;2],
    pub colors:[u32;3],
    pub width:u8,
    pub opacity:u8,
    pub through:bool,
    pub errors:bool,
    pub focus:bool,
    pub advance:bool,
}
impl Default for Options {
    fn default()->Self {
        Self{modes:[Display::Hologram,Display::Combined],colors:COLORS,width:2,opacity:100,
            through:false,errors:false,focus:true,advance:false}
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Change { Cycle, Color(usize), Width(i8), Opacity(i8), Through, Errors, Focus, Advance, Reset }

impl Options {
    // Keep the beta.3 keys and choice order: Horizon uses the default only
    // when no valid preference was stored for this game mode.
    fn mode_specs()->[SettingSpec;2] {
        let defaults=Self::default().modes;
        std::array::from_fn(|i|SettingSpec::choice(MODES[i],format!("setting.finterlab.{}",MODES[i]),
            ["setting.finterlab.hologram","setting.finterlab.outline","setting.finterlab.combined"],
            defaults[i] as usize))
    }
    pub fn register(r:&mut dyn mod_api::Registrar) {
        let label=|key:&str|format!("setting.finterlab.{key}");
        for spec in Self::mode_specs() {let _=r.register_setting(spec);}
        for (key,color) in RGB.into_iter().zip(COLORS) {
            let _=r.register_setting(SettingSpec::color(key,label(key),color));
        }
        for (key,value) in FLAGS.into_iter().zip(Self::default().flags()) {
            let _=r.register_setting(SettingSpec::toggle(key,label(key),value));
        }
        for (key,min,max,step,value) in [("outline_width",1.,5.,1.,2.),("outline_opacity",10.,100.,10.,100.)] {
            let _=r.register_setting(SettingSpec::range(key,label(key),min,max,step,value));
        }
    }
    fn flags(self)->[bool;4] {[self.through,self.errors,self.focus,self.advance]}
    pub fn mode(self,survival:bool)->Display {self.modes[survival as usize]}
    pub fn read(host:&dyn ClientHost)->Self {
        let mut v=Self::default();
        for (i,key) in MODES.into_iter().enumerate() {
            v.modes[i]=match host.setting_choice(key) {
                Some(0)=>Display::Hologram,Some(1)=>Display::Outline,Some(2)=>Display::Combined,_=>v.modes[i],
            };
        }
        for (i,key) in RGB.into_iter().enumerate() {
            v.colors[i]=host.setting_color(key).unwrap_or(COLORS[i])&0xffffff;
        }
        let range=|key,min,max,default|host.setting_f64(key).filter(|n|n.is_finite())
            .map_or(default,|n|n.round().clamp(min,max) as u8);
        v.width=range("outline_width",1.,5.,2);
        v.opacity=range("outline_opacity",10.,100.,100);
        for (key,slot) in FLAGS.into_iter().zip([&mut v.through,&mut v.errors,&mut v.focus,&mut v.advance]) {
            *slot=host.setting_bool(key).unwrap_or(*slot);
        }
        v
    }
    fn changed(mut self,survival:bool,change:Change)->Self {
        use Change::*;
        match change {
            Cycle=>self.modes[survival as usize]=match self.mode(survival) {
                Display::Hologram=>Display::Outline,Display::Outline=>Display::Combined,Display::Combined=>Display::Hologram,
            },
            Color(i)=>if let Some(c)=self.colors.get_mut(i) {
                *c=SWATCHES[SWATCHES.iter().position(|v|v==c).map_or(0,|n|(n+1)%SWATCHES.len())];
            }
            Width(d)=>self.width=self.width.saturating_add_signed(d).clamp(1,5),
            Opacity(d)=>self.opacity=self.opacity.saturating_add_signed(d).clamp(10,100),
            Through=>self.through=!self.through,
            Errors=>self.errors=!self.errors,
            Focus=>self.focus=!self.focus,
            Advance=>self.advance=!self.advance,
            Reset=>return Self::default(),
        }
        self
    }
    fn entries(self)->impl Iterator<Item=(&'static str,String)> {
        MODES.into_iter().zip(self.modes.map(|m|(m as u8).to_string()))
            .chain(RGB.into_iter().zip(self.colors.map(|c|format!("#{c:06X}"))))
            .chain(FLAGS.into_iter().zip(self.flags().map(|v|v.to_string())))
            .chain([("outline_width",self.width.to_string()),("outline_opacity",self.opacity.to_string())])
    }
}
impl crate::FinterLab {
    pub fn change_outline(&self,host:&mut dyn ClientHost,survival:bool,change:Change)->Result<Options,String> {
        let old=Options::read(host);
        let new=old.changed(survival,change);
        for ((key,value),(_,prev)) in new.entries().zip(old.entries()) {
            if value!=prev {host.set_setting(crate::shelf::ID,key,&value);}
        }
        let saved=Options::read(host);
        let mut st=self.state();
        st.rendering.outline=saved;
        if saved!=new {return Err(st.lang.text("No se pudo guardar el ajuste.","Could not save setting.").into());}
        Ok(saved)
    }
}

// Block-local coordinates in 1/256ths. Shared ends compare exactly even near
// world borders. A cube needs no per-palette allocation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Edge { axis:usize, start:Pos, end:i32 }
const UNIT:i32=256;
fn cube()->[Edge;12] {
    std::array::from_fn(|i|{
        let axis=i/4;
        let mut start=[0;3];
        start[(axis+1)%3]=(i as i32&1)*UNIT;
        start[(axis+2)%3]=((i as i32>>1)&1)*UNIT;
        Edge{axis,start,end:UNIT}
    })
}

// Trace the union, not each box. Around a true edge one or three quadrants
// are occupied (or two diagonally touching quadrants). Flat seams disappear.
fn contours(shape:Option<StateCollision>)->Vec<Edge> {
    let Some(StateCollision::Fixed(boxes)|StateCollision::Contextual(boxes))=shape else{return vec![]};
    if boxes.len()>64 {return vec![];}
    let boxes:Vec<_>=boxes.into_iter().filter(|b|b.iter().all(|x|x.is_finite()))
        .map(|b|b.map(|v|(v.clamp(0.,1.)*256.).round() as i32))
        .filter(|b|(0..3).all(|i|b[i]<b[i+3])).collect();
    if boxes.is_empty() || boxes==[[0,0,0,UNIT,UNIT,UNIT]] {return vec![];}
    let coords:[Vec<i32>;3]=std::array::from_fn(|a|{
        let mut values:Vec<_>=boxes.iter().flat_map(|b|[b[a],b[a+3]]).collect();
        values.sort_unstable();values.dedup();values
    });
    // Bound pathological modded palettes, independently of plan volume.
    if coords.iter().map(Vec::len).product::<usize>()*boxes.len()>65536 {return vec![];}
    let mut edges=Vec::new();
    for a in 0..3 {
        let (u,v)=((a+1)%3,(a+2)%3);
        for &x in &coords[u] {for &y in &coords[v] {
            let mut open=None;
            for pair in coords[a].windows(2) {
                let mut bits=0;
                for b in &boxes {
                    if b[a]>pair[0] || b[a+3]<pair[1] {continue;}
                    let side=|i:usize,t|if t<b[i] || t>b[i+3] {0}else if t==b[i] {2}else if t==b[i+3] {1}else{3};
                    let col=side(u,x);
                    bits|=match side(v,y) {1=>col,2=>col<<2,3=>col*5,_=>0};
                }
                if matches!(bits,1|2|4|8|7|11|13|14|6|9) {
                    open.get_or_insert(pair[0]);
                }else if let Some(start)=open.take() {
                    edges.push(segment(a,x,y,start,pair[0]));
                }
            }
            if let Some(start)=open {edges.push(segment(a,x,y,start,coords[a][coords[a].len()-1]));}
        }}
    }
    edges
}
fn segment(axis:usize,x:i32,y:i32,lo:i32,end:i32)->Edge {
    let mut start=[0;3];
    start[axis]=lo;start[(axis+1)%3]=x;start[(axis+2)%3]=y;
    Edge{axis,start,end}
}

fn kind(mark:Mark)->Option<u8> {
    match mark {
        Mark::Outside|Mark::Done=>None,
        Mark::Unknown|Mark::Missing=>Some(0),
        Mark::Reorient=>Some(1),
        _=>Some(2),
    }
}

// One lane per world grid edge. Splitting partially coincident runs also
// handles a slab next to a full block. Higher priority wins shared pixels.
#[derive(Hash,PartialEq,Eq,Clone,Copy)]
struct Lane {axis:usize,cell:i32,u:i64,v:i64}
#[derive(Clone,Copy)]
struct Run {lo:i32,hi:i32,rank:u8,lane:Lane}
#[derive(Default)]
struct Batch {
    heads:HashMap<Lane,usize>,
    runs:Vec<(Run,Option<usize>)>,
}
impl Batch {
    fn insert(&mut self,run:Run) {
        let mut cursor=self.heads.get(&run.lane).copied();
        while let Some(i)=cursor {
            let (prev,next)=self.runs[i];
            cursor=next;
            let (lo,hi)=(prev.lo.max(run.lo),prev.hi.min(run.hi));
            if lo>=hi {continue;}
            if prev.rank>=run.rank {
                if run.lo<lo {self.insert(Run{hi:lo,..run});}
                if run.hi>hi {self.insert(Run{lo:hi,..run});}
                return;
            }
            if prev.lo==lo && prev.hi==hi {
                self.runs[i].0=Run{lo,hi,..run};
                if run.lo<lo {self.insert(Run{hi:lo,..run});}
                if run.hi>hi {self.insert(Run{lo:hi,..run});}
                return;
            }
            self.runs[i].0=if prev.lo<lo {Run{hi:lo,..prev}}else{Run{lo:hi,..prev}};
            if prev.lo<lo && prev.hi>hi {self.insert(Run{lo:hi,..prev});}
        }
        let next=self.heads.insert(run.lane,self.runs.len());
        self.runs.push((run,next));
    }
    fn add(&mut self,p:Pos,edges:&[Edge],rank:u8) {
        for &Edge{axis,start,end} in edges {
            let at=|i:usize|i64::from(p[i])*256+i64::from(start[i]);
            let lane=Lane{axis,cell:p[axis],u:at((axis+1)%3),v:at((axis+2)%3)};
            self.insert(Run{lo:start[axis],hi:end,rank,lane});
        }
    }
}
impl Run {
    fn line(self,camera:Camera,opt:Options)->WorldLine {
        let Lane{axis,cell,u,v}=self.lane;
        let point=|t:i32|{
            let mut p=camera.min;
            p[axis]+=f64::from(cell)+f64::from(t)/256.;
            p[(axis+1)%3]+=u as f64/256.;
            p[(axis+2)%3]+=v as f64/256.;
            crate::render::bias_edge(p,camera.eye)
        };
        let mut rgb=opt.colors[usize::from(self.rank%3)];
        let mut width=opt.width;
        if self.rank>=3 {
            width=(width+1).min(5);
            rgb=((rgb&0xfefefe)>>1)+0x808080;
        }
        let argb=rgb|((u32::from(opt.opacity)*255+50)/100)<<24;
        WorldLine::new(point(self.lo),point(self.hi),argb,f32::from(width),
            if opt.through {WorldDepth::ThroughWalls}else{WorldDepth::Tested})
    }
}

#[derive(Clone,Copy,PartialEq)]
struct Key {camera:Camera,opt:Options,y:Option<i32>,target:Option<usize>,selected:Option<usize>,free:usize}
#[derive(Default)]
pub struct Cache {
    palette:Vec<Vec<Edge>>,
    grid:Option<(bool,Grid)>,
    last:Option<Key>,
    batch:Batch,
    lines:Vec<WorldLine>,
    stats:crate::sections::Stats,
}
impl Cache {
    pub fn shape(&mut self,shape:Option<StateCollision>) {self.palette.push(contours(shape));}
    fn grid(slot:&mut Option<(bool,Grid)>,span:Pos,errors:bool)->&mut Grid {
        if slot.as_ref().is_some_and(|(e,_)|*e!=errors) {*slot=None;}
        &mut slot.get_or_insert_with(||(errors,Grid::outlines(span,errors))).1
    }
    pub fn errors(&mut self,span:Pos)->&mut Grid {
        Self::grid(&mut self.grid,span,true)
    }
    pub fn patch(&mut self,guide:&View,changed:&[Pos]) {
        self.last=None;
        if let Some((_,grid))=&mut self.grid {
            grid.patch(&Geometry{clip:&guide.clip,shapes:&[],guide:Some(guide),hidden:&[],faces:false},changed);
        }
    }
    pub fn stage(&mut self,clip:&Blueprint,map:Mapping,mut camera:Camera,guide:Option<&View>,
                 opt:Options,target:Option<usize>,free:usize)->(&[WorldLine],crate::sections::Stats) {
        camera.solid=false;
        let y=guide.and_then(|g|g.layer);
        let selected=guide.and_then(|g|g.selected);
        let key=Key{camera,opt,y,target,selected,free};
        if self.last==Some(key) {return (&self.lines,self.stats);}
        let errors=opt.errors && guide.is_some();
        let palette=&self.palette;
        let grid=Self::grid(&mut self.grid,clip.span,errors);
        let geo=Geometry{clip,shapes:&[],guide,hidden:&[],faces:false};
        let batch=&mut self.batch;
        batch.heads.clear();batch.runs.clear();
        let full=cube();
        let mut push=|pos,i:usize|{
            let mark=guide.map_or(Mark::Missing,|g|g.marks[i]);
            let Some(color)=kind(mark) else{return true};
            if errors && color==0 {return true;}
            let Some(id)=clip.data[i].checked_sub(1) else{return true};
            let edges=palette.get(usize::from(id)).filter(|e|!e.is_empty()).map_or(&full[..],Vec::as_slice);
            let rank=color+if target==Some(i) {6}else if selected==Some(i) {3}else{0};
            batch.add(pos,edges,rank);
            batch.runs.len()<=free
        };
        if let Some(g)=guide {
            for i in [target,selected].into_iter().flatten().filter(|i|g.range().contains(i)) {
                push(crate::blueprint::local(clip.span,i),i);
            }
        }
        self.stats=grid.visit_visible(&geo,map,camera,free,y,|p,i,_|push(p,i));
        self.lines.clear();
        self.lines.extend(batch.runs.iter().take(free).map(|(r,_)|r.line(camera,opt)));
        self.last=(self.stats.pending==0).then_some(key);
        (&self.lines,self.stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::Pose,survival::{compare,Guide}};

    fn stage<'a>(cache:&'a mut Cache,g:&Guide,opt:Options)->&'a [WorldLine] {
        let pose=Pose::new([0;3],0,false).unwrap().with_span(g.view.clip.span);
        let camera=Camera{eye:[0.,3.,5.],min:[0.;3],frustum:None,solid:false};
        cache.stage(&g.view.clip,Mapping::new(pose,true),camera,Some(&g.view),opt,g.pointed,4096).0
    }

    #[test]
    fn only_observations_change_edges_even_between_conflicts() {
        let name="minecraft:oak_stairs[facing=north,half=bottom,shape=straight]";
        let clip=Blueprint::new([1;3],vec![name.into()],vec![1]).unwrap();
        let mut g=Guide::new(clip.into(),[0;3],(0,2)).unwrap();
        let mut cache=Cache::default();
        let opt=Options::default();
        for (actual,color) in [
            ("minecraft:air",Some(0xff4295ff)),("minecraft:air",Some(0xff4295ff)),
            ("minecraft:stone",Some(0xffef4444)),
            ("minecraft:oak_stairs[facing=east,half=bottom,shape=straight]",Some(0xfff5c542)),
            ("minecraft:oak_stairs[facing=north,half=bottom,shape=outer_left,waterlogged=true]",None),
            ("minecraft:air",Some(0xff4295ff)),
        ] {
            g.scan(|_,s|compare(s,actual));
            if !g.changed.is_empty(){cache.patch(&g.view,&g.changed);}
            let lines=stage(&mut cache,&g,opt);
            assert_eq!(lines.len(),if color.is_some(){12}else{0});
            assert!(lines.iter().all(|l|Some(l.color)==color && l.width==2. && l.depth==WorldDepth::Tested));
        }
        assert!(stage(&mut cache,&g,Options{errors:true,..opt}).is_empty());
        g.pointed=Some(0);
        let l=stage(&mut cache,&g,Options{opacity:10,through:true,..opt})[0];
        assert_eq!((l.width,l.color>>24,l.depth),(3.,26,WorldDepth::ThroughWalls));
    }

    #[test]
    fn exact_shared_edges_and_layer_transition() {
        let clip=Blueprint::new([2,2,1],vec!["minecraft:stone".into()],vec![1,1,1,0]).unwrap();
        let mut g=Guide::new(clip.into(),[0;3],(0,2)).unwrap();
        let mut cache=Cache::default();
        let opt=Options::default();
        assert!(!opt.advance);
        assert_eq!(stage(&mut cache,&g,opt).len(),28);
        g.change(1);
        assert_eq!(stage(&mut cache,&g,opt).len(),20);
        let before=g.current();
        g.scan(|_,_|Mark::Done);
        assert!(g.completed_layer(before));
        cache.patch(&g.view,&g.changed);
        g.change(1);
        assert!(!g.completed_layer(g.current()));
        assert!(stage(&mut cache,&g,opt).is_empty());
        g.change(0);
        g.scan(|_,_|Mark::Missing);
        let before=g.current();
        g.scan(|_,_|Mark::Done);
        assert!(!g.completed_layer(before));
    }

    #[test]
    fn stair_union_and_partial_overlaps() {
        let steps=contours(Some(StateCollision::Fixed(vec![[0.,0.,0.,1.,0.5,1.],[0.,0.5,0.5,1.,1.,1.]])));
        assert_eq!(steps.len(),18);
        let slab=contours(Some(StateCollision::Fixed(vec![[0.,0.,0.,1.,0.5,1.]])));
        assert_eq!(slab.len(),12);
        let mut batch=Batch::default();
        batch.add([0;3],&cube(),0);
        batch.add([1,0,0],&slab,2);
        assert_eq!(batch.runs.len(),23);
        for (i,(r,_)) in batch.runs.iter().enumerate() {
            assert!(batch.runs[..i].iter().all(|(p,_)|p.lane!=r.lane || p.hi<=r.lo || p.lo>=r.hi));
        }
    }

    #[test]
    fn independent_modes_and_reset() {
        use mod_api::SettingValue::Choice;
        let base=Options::default();
        assert_eq!((base.mode(true),base.mode(false)),(Display::Combined,Display::Hologram));
        let [creative,survival]=Options::mode_specs();
        assert_eq!(creative.read(None),Choice(0));
        assert_eq!(survival.read(None),Choice(2));
        for spec in [creative,survival] {
            for i in 0..3 {
                assert_eq!(spec.read(Some(&i.to_string())),Choice(i));
            }
        }
        let edited=base.changed(true,Change::Cycle).changed(true,Change::Advance).changed(true,Change::Color(0));
        assert_eq!(edited.mode(true),Display::Hologram);
        assert_eq!(edited.changed(true,Change::Cycle).mode(true),Display::Outline);
        assert_eq!(edited.mode(false),Display::Hologram);
        assert_eq!(edited.changed(true,Change::Reset),base);
    }
}
