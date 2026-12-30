//! Smart Outline: palette-local edges, section membership and a transient line batch.
use crate::{blueprint::{Blueprint,index},lang::Language,scene::Pos,sections::{BUILD_CELLS,Camera,Geometry,Grid,Mapping,Shape,SIDE},
    survival::{Mark,View}};
use mod_api::{ClientHost,SettingSpec,StateCollision,WorldDepth,WorldLine};
use std::collections::HashMap;

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Display { #[default] Hologram, Outline, Combined, Hidden }
impl Display {
    pub fn models(self)->bool {matches!(self,Self::Hologram|Self::Combined)}
    pub fn outlines(self)->bool {matches!(self,Self::Outline|Self::Combined)}
    pub fn label(self,lang:Language)->&'static str {
        match self {
            Self::Hologram=>lang.text("Holograma","Hologram"),
            Self::Outline=>"Outline",
            Self::Combined=>lang.text("Combinado","Combined"),
            Self::Hidden=>lang.text("Oculto","Hidden"),
        }
    }
}

const COLORS:[u32;3]=[0x4295ff,0xf5c542,0xef4444];
const SWATCHES:[u32;10]=[COLORS[0],COLORS[1],COLORS[2],0x36dfbd,0xff8c42,0xdf79ff,0xff75ac,0x84ef5a,0x60eaff,0xffffff];
const RGB:[&str;3]=["outline_pending","outline_direction","outline_material"];
const FLAGS:[&str;5]=["outline_xray","outline_errors","outline_focus","outline_advance","outline_missing"];
const MODES:[&str;2]=["outline_creative","outline_survival"];

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Options {
    pub(crate) modes:[Display;2],
    pub colors:[u32;3],
    pub width:u8,
    pub opacity:u8,
    pub through:bool,
    pub errors:bool,
    pub missing:bool,
    pub focus:bool,
    pub advance:bool,
}
impl Default for Options {
    fn default()->Self {
        Self{modes:[Display::Hologram,Display::Combined],colors:COLORS,width:2,opacity:100,
            through:false,errors:false,missing:false,focus:true,advance:false}
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Change { Cycle, Models, Lines, Rgb(usize,u32), Color(usize), Width(i8), Opacity(i8), Through, Errors, Focus, Advance, Reset }

impl Options {
    // Keep the beta.3 keys and choice order: Horizon uses the default only
    // when no valid preference was stored for this game mode.
    fn mode_specs()->[SettingSpec;2] {
        let defaults=Self::default().modes;
        std::array::from_fn(|i|SettingSpec::choice(MODES[i],format!("setting.finterlab.{}",MODES[i]),
            ["setting.finterlab.hologram","setting.finterlab.outline","setting.finterlab.combined","setting.finterlab.hidden"],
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
        for (key,min,max,step,value) in [("outline_width",1.,5.,1.,2.),("outline_opacity",10.,100.,1.,100.)] {
            let _=r.register_setting(SettingSpec::range(key,label(key),min,max,step,value));
        }
    }
    fn flags(self)->[bool;5] {[self.through,self.errors,self.focus,self.advance,self.missing]}
    pub fn mode(self,survival:bool)->Display {self.modes[survival as usize]}
    pub fn read(host:&dyn ClientHost)->Self {
        let mut v=Self::default();
        for (i,key) in MODES.into_iter().enumerate() {
            v.modes[i]=match host.setting_choice(key) {
                Some(0)=>Display::Hologram,Some(1)=>Display::Outline,Some(2)=>Display::Combined,Some(3)=>Display::Hidden,_=>v.modes[i],
            };
        }
        for (i,key) in RGB.into_iter().enumerate() {
            v.colors[i]=host.setting_color(key).unwrap_or(COLORS[i])&0xffffff;
        }
        let range=|key,min,max,default|host.setting_f64(key).filter(|n|n.is_finite())
            .map_or(default,|n|n.round().clamp(min,max) as u8);
        v.width=range("outline_width",1.,5.,2);
        v.opacity=range("outline_opacity",10.,100.,100);
        for (key,slot) in FLAGS.into_iter().zip([&mut v.through,&mut v.errors,&mut v.focus,&mut v.advance,&mut v.missing]) {
            *slot=host.setting_bool(key).unwrap_or(*slot);
        }
        v
    }
    fn changed(mut self,survival:bool,change:Change)->Self {
        use Change::*;
        match change {
            Cycle=>self.modes[survival as usize]=match self.mode(survival) {
                Display::Hologram=>Display::Outline,Display::Outline=>Display::Combined,Display::Combined|Display::Hidden=>Display::Hologram,
            },
            Models|Lines=>{
                let d=self.mode(survival);
                self.modes[survival as usize]=match (d.models()^(change==Models),d.outlines()^(change==Lines)) {
                    (false,false)=>Display::Hidden,(true,false)=>Display::Hologram,
                    (false,true)=>Display::Outline,(true,true)=>Display::Combined,
                };
            }
            Rgb(i,v)=>if let Some(c)=self.colors.get_mut(i){*c=v&0xffffff;},
            Color(i)=>if let Some(c)=self.colors.get_mut(i) {
                *c=SWATCHES[SWATCHES.iter().position(|v|v==c).map_or(0,|n|(n+1)%SWATCHES.len())];
            }
            Width(d)=>self.width=self.width.saturating_add_signed(d).clamp(1,5),
            Opacity(d)=>self.opacity=self.opacity.saturating_add_signed(d).clamp(10,100),
            Through=>self.through=!self.through,
            Errors=>{
                (self.errors,self.missing)=if self.errors {(false,true)}else if self.missing {(false,false)}else{(true,false)};
            }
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
struct Edge { axis:usize, start:Pos, end:i32, faces:u8 }
const UNIT:i32=256;
const FACE:[usize;3]=[4,0,2];
fn cube()->[Edge;12] {
    std::array::from_fn(|i|{
        let axis=i/4;
        let mut start=[0;3];
        start[(axis+1)%3]=(i as i32&1)*UNIT;
        start[(axis+2)%3]=((i as i32>>1)&1)*UNIT;
        let faces=[(axis+1)%3,(axis+2)%3].into_iter().fold(0,|m,a|m|1<<(FACE[a]+usize::from(start[a]>0)));
        Edge{axis,start,end:UNIT,faces}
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
                // Track changes of normal even along a continuous edge.
                let mut faces=0;
                if matches!(bits,1|2|4|8|7|11|13|14|6|9) {
                    for (axis,shift,low) in [(u,1,5),(v,2,3)] {
                        let l=bits&low;
                        let h=(bits>>shift)&low;
                        if h & !l !=0 {faces|=1<<FACE[axis];}
                        if l & !h !=0 {faces|=2<<FACE[axis];}
                    }
                }
                if let Some((start,prev))=open && prev!=faces {
                    edges.push(segment(a,x,y,start,pair[0],prev));
                    open=None;
                }
                if faces!=0 {open.get_or_insert((pair[0],faces));}
            }
            if let Some((start,faces))=open {edges.push(segment(a,x,y,start,coords[a][coords[a].len()-1],faces));}
        }}
    }
    edges
}
fn segment(axis:usize,x:i32,y:i32,lo:i32,end:i32,faces:u8)->Edge {
    let mut start=[0;3];
    start[axis]=lo;start[(axis+1)%3]=x;start[(axis+2)%3]=y;
    Edge{axis,start,end,faces}
}

fn kind(mark:Mark)->Option<u8> {
    match mark {
        Mark::Outside|Mark::Done=>None,
        Mark::Unknown|Mark::Missing=>Some(0),
        Mark::Reorient=>Some(1),
        _=>Some(2),
    }
}

// A lane is an entire axis-parallel line in plan space, including across
// section boundaries. i64 keeps the fractional coordinates exact on long axes.
#[derive(PartialEq,Eq,PartialOrd,Ord,Clone,Copy)]
struct Lane {axis:usize,u:i64,v:i64}
#[derive(Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
struct Run {faces:u8,lane:Lane,lo:i64,hi:i64,rank:u8}
#[derive(Default)]
struct Batch {runs:Vec<Run>}
impl Batch {
    fn surface(&mut self,p:Pos,edges:&[Edge],mask:u8,rank:u8){
        if mask==63 {return;}
        for &Edge{axis,start,end,faces} in edges {
            let faces=if mask==255 {0}else{faces & !mask};
            if mask!=255 && faces==0 {continue;}
            let at=|i:usize|i64::from(p[i])*256+i64::from(start[i]);
            let lane=Lane{axis,u:at((axis+1)%3),v:at((axis+2)%3)};
            self.runs.push(Run{faces,lane,lo:at(axis),hi:i64::from(p[axis])*256+i64::from(end),rank});
        }
    }
    fn add(&mut self,p:Pos,edges:&[Edge],rank:u8) {self.surface(p,edges,255,rank);}
    // Sweep starts in order. Only the farthest active end of each colour /
    // highlight matters. Never bridge a gap or overdraw a lower-priority edge.
    fn compact(&mut self,out:&mut Vec<Run>) {
        out.clear();
        self.runs.sort_unstable();
        for group in self.runs.chunk_by(|a,b|a.faces==b.faces && a.lane==b.lane) {
            let lane=group[0].lane;
            let faces=group[0].faces;
            let mut ends=[i64::MIN;9];
            let mut lo=group[0].lo;
            let mut input=group.iter().peekable();
            loop {
                while let Some(r)=input.next_if(|r|r.lo==lo) {
                    let end=&mut ends[r.rank as usize];
                    *end=(*end).max(r.hi);
                }
                let next=input.peek().map_or(i64::MAX,|r|r.lo);
                if let Some(rank)=ends.iter().rposition(|&end|end>lo) {
                    let hi=ends[rank].min(next);
                    let rank=rank as u8;
                    if let Some(r)=out.last_mut() && r.faces==faces && r.lane==lane && r.hi==lo && r.rank==rank {
                        r.hi=hi;
                    }else{out.push(Run{faces,lane,lo,hi,rank});}
                    lo=hi;
                }else if next==i64::MAX {break;}else{lo=next;}
            }
        }
        self.runs.clear();
    }
}
impl Run {
    fn facing(self,eye:[f64;3])->bool {
        if self.faces==0 {return true;}
        let Lane{axis,u,v}=self.lane;
        for (a,c) in [((axis+1)%3,u),((axis+2)%3,v)] {
            let delta=eye[a]*256.-c as f64;
            if (delta< -1e-6 && self.faces & (1<<FACE[a])!=0) ||
               (delta> 1e-6 && self.faces & (2<<FACE[a])!=0) {return true;}
        }
        false
    }
    fn line(self,camera:Camera,opt:Options)->WorldLine {
        let Lane{axis,u,v}=self.lane;
        let point=|t:i64|{
            let mut p=camera.min;
            p[axis]+=t as f64/256.;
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
    fn region(self)->[i32;3] {
        let Lane{axis,u,v}=self.lane;
        let mut p=[0;3];
        let tile=|x:i64|(x/i64::from(SIDE*UNIT)) as i32;
        p[axis]=tile((self.lo+self.hi)/2);
        p[(axis+1)%3]=tile(u);
        p[(axis+2)%3]=tile(v);
        p
    }
}

// Only used when even the merged geometry exceeds the view's budget. Keep
// highlights first, then distribute runs round-robin over spatial regions.
// Within each region favour conflicts, then longer spans. Never rotate samples.
fn distribute(runs:&mut [Run]) {
    use std::cmp::Reverse;
    runs.sort_unstable_by_key(|r|(r.region(),Reverse(r.rank),Reverse(r.hi-r.lo),*r));
    let mut keys=Vec::with_capacity(runs.len());
    let mut round=0;
    for (i,r) in runs.iter().enumerate() {
        if i==0 || r.region()!=runs[i-1].region(){round=0;}
        keys.push((Reverse(r.rank/3),round,Reverse(r.rank),i));
        round+=1;
    }
    keys.sort_unstable();
    let sorted:Vec<_>=keys.into_iter().map(|(_,_,_,i)|runs[i]).collect();
    runs.copy_from_slice(&sorted);
}

#[derive(Default)]
struct Tile {
    runs:Vec<Run>,
    seen:bool,
    sampled:usize,
    reduced:bool,
}

#[derive(Clone,Copy,PartialEq)]
struct Key {camera:Camera,opt:Options,y:Option<i32>,target:Option<usize>,selected:Option<usize>,free:usize}
#[derive(Default)]
pub struct Cache {
    palette:Vec<Vec<Edge>>,
    shapes:Vec<Shape>,
    grid:Option<(bool,Grid)>,
    last:Option<Key>,
    batch:Batch,
    tiles:HashMap<usize,Tile>,
    merged:Vec<Run>,
    spans:Vec<(i64,i64)>,
    dirty:bool,
    pub partial:bool,
    lines:Vec<WorldLine>,
    stats:crate::sections::Stats,
}
impl Cache {
    pub fn shape(&mut self,kind:Shape,shape:Option<StateCollision>) {
        self.shapes.push(kind);
        self.palette.push(contours(shape));
    }
    pub fn reuse_membership(&mut self,old:Self){self.grid=old.grid;}
    fn grid(slot:&mut Option<(bool,Grid)>,span:Pos,errors:bool)->&mut Grid {
        if slot.as_ref().is_some_and(|(e,_)|*e!=errors) {*slot=None;}
        &mut slot.get_or_insert_with(||(errors,Grid::outlines(span,errors))).1
    }
    pub fn errors(&mut self,span:Pos)->&mut Grid {
        if self.grid.as_ref().is_some_and(|(errors,_)|!*errors) {
            self.tiles.clear();
            self.last=None;
        }
        Self::grid(&mut self.grid,span,true)
    }
    pub fn patch(&mut self,guide:&View,changed:&[Pos]) {
        if let Some((_,grid))=&mut self.grid {
            for &p in changed {
                let tile=grid.outline_tile(p);
                self.tiles.remove(&tile);
                for axis in 0..3 {
                    for step in [-1,1] {
                        let mut q=p;
                        q[axis]+=step;
                        if !(0..guide.clip.span[axis]).contains(&q[axis]) {continue;}
                        let neighbour=grid.outline_tile(q);
                        if neighbour!=tile {self.tiles.remove(&neighbour);}
                    }
                }
            }
            grid.patch(&Geometry{clip:&guide.clip,shapes:&[],guide:Some(guide),hidden:&[],faces:false},changed);
        }
        self.dirty=true;
    }
    pub fn stage(&mut self,clip:&Blueprint,map:Mapping,mut camera:Camera,guide:Option<&View>,
                 opt:Options,target:Option<usize>,free:usize)->(&[WorldLine],crate::sections::Stats) {
        camera.solid=false;
        let y=guide.and_then(|g|g.layer);
        let selected=guide.and_then(|g|g.selected);
        let errors=opt.errors && guide.is_some();
        let missing=opt.missing && !errors && guide.is_some();
        let geo=Geometry{clip,shapes:&self.shapes,guide,hidden:&[],faces:false};
        let eye=crate::scene::minus(camera.eye,camera.min);
        let key=Key{camera,opt,y,target,selected,free};
        if !self.dirty && self.last==Some(key) && self.stats.pending==0 {return (&self.lines,self.stats);}
        let reset=self.last.is_some_and(|old|old.y!=y || old.opt.errors!=opt.errors || old.opt.missing!=opt.missing || old.opt.through!=opt.through);
        if reset
            || self.grid.as_ref().is_some_and(|(e,_)|*e!=errors) {self.tiles.clear();}
        let palette=&self.palette;
        let grid=Self::grid(&mut self.grid,clip.span,errors);
        let batch=&mut self.batch;
        let full=cube();
        let edges=|i:usize|{
            let id=usize::from(clip.data[i])-1;
            palette.get(id).filter(|e|!e.is_empty()).map_or(&full[..],Vec::as_slice)
        };
        let (mut stats,sections)=grid.outline_sections(&geo,map,camera,y);
        let cells:usize=sections.clone().map(|(_,s)|s.outline_count(y)).sum();
        // Newly visible or edited tiles share the existing preparation budget.
        // Already cached tiles cost no cell visits. Never punch periodic gaps
        // into a long straight run just because the view contains many cells.
        let mut work=0;
        let sections_in_view=sections.clone().count().max(1);
        let mut rebuild=std::mem::take(&mut self.dirty) || reset || self.last.is_none_or(|old|
            old.target!=target || old.selected!=selected || old.free!=free);
        self.partial=false;
        for (j,section) in sections {
            let count=section.outline_count(y);
            if count==0 {continue;}
            // Share the retained run budget by cell count. A tile trimmed in
            // a wider view must recover its detail when more room is available.
            let quota=(BUILD_CELLS*count).div_ceil(cells).max(BUILD_CELLS/sections_in_view);
            if work<BUILD_CELLS && self.tiles.get(&j).is_some_and(|t|t.reduced && t.runs.len()<quota) {
                self.tiles.remove(&j);
            }
            if work>=BUILD_CELLS && !self.tiles.contains_key(&j) {
                stats.pending+=1;
                continue;
            }
            let tile=self.tiles.entry(j).or_insert_with(||{
                work+=count;
                rebuild=true;
                let mut tile=Tile::default();
                let mut used=0;
                for p in section.outline_cells(y) {
                    let i=index(clip.span,p);
                    let mark=guide.map_or(Mark::Missing,|g|g.marks[i]);
                    let Some(rank)=kind(mark) else{continue};
                    if missing && rank!=0 {used+=1;continue;}
                    let shape=edges(i);
                    if batch.runs.len()+shape.len()>BUILD_CELLS {break;}
                    if opt.through {batch.add(map.point(p),shape,rank);}
                    else {
                        let mask=geo.outline_mask(p,i,y.is_some(),errors);
                        if mask!=63 {batch.surface(map.point(p),shape,map.world_mask(mask),rank);}
                    }
                    used+=1;
                }
                tile.sampled=count-used;
                batch.compact(&mut tile.runs);
                tile
            });
            if tile.reduced && tile.runs.len()<quota {stats.pending+=1;}
            if tile.runs.len()>quota {
                if !tile.reduced {distribute(&mut tile.runs);}
                tile.runs.truncate(quota);
                tile.runs.shrink_to_fit();
                tile.reduced=true;
                rebuild=true;
            }
            tile.seen=true;
            stats.sampled+=tile.sampled;
            stats.submitted+=count-tile.sampled;
            self.partial|=tile.reduced;
        }
        self.tiles.retain(|_,tile|{
            let seen=std::mem::take(&mut tile.seen);
            rebuild|=!seen;
            seen
        });
        if !rebuild && !opt.through && let Some(old)=self.last {
            let prev=crate::scene::minus(old.camera.eye,old.camera.min);
            // Target and selection use the same face normals as their tiles.
            rebuild=eye!=prev && self.tiles.values().any(|t|
                t.runs.iter().any(|r|r.facing(prev)!=r.facing(eye)));
        }
        if rebuild {
            for tile in self.tiles.values(){
                batch.runs.extend(tile.runs.iter().filter(|r|r.facing(eye)).map(|r|Run{faces:0,..*r}));
            }
            if let Some(g)=guide {
                for i in [target,selected].into_iter().flatten().filter(|i|g.range().contains(i)) {
                    let Some(rank)=kind(g.marks[i]) else{continue};
                    if (errors && rank==0) || (missing && rank!=0) || clip.data[i]==0 {continue;}
                    let p=crate::blueprint::local(clip.span,i);
                    let start=batch.runs.len();
                    let mask=if opt.through {255}else{map.world_mask(geo.outline_mask(p,i,y.is_some(),errors))};
                    batch.surface(map.point(p),edges(i),mask,rank+if target==Some(i){6}else{3});
                    let mut j=start;
                    while j<batch.runs.len(){
                        if batch.runs[j].facing(eye){batch.runs[j].faces=0;j+=1;}
                        else {batch.runs.swap_remove(j);}
                    }
                }
            }
            batch.compact(&mut self.merged);
            if self.merged.len()>free {distribute(&mut self.merged);}
        }
        self.lines.clear();
        let mut budget=BUILD_CELLS*2;
        'runs: for &run in &self.merged {
            let line=run.line(camera,opt);
            if camera.frustum.is_some_and(|f|
                f.outside(crate::scene::minus(line.from,camera.eye),crate::scene::minus(line.to,camera.eye))) {
                continue;
            }
            self.spans.clear();
            self.spans.push((run.lo,run.hi));
            if !opt.through && !visibility::clip(&geo,map,eye,run,y,errors,&mut self.spans,&mut budget) {
                self.partial=true;break;
            }
            for &(lo,hi) in &self.spans {
                if self.lines.len()==free {self.partial=true;break 'runs;}
                self.lines.push(if lo==run.lo && hi==run.hi {line}else{Run{lo,hi,..run}.line(camera,opt)});
            }
        }
        self.stats=stats;
        self.last=Some(key);
        (&self.lines,self.stats)
    }
}

#[path="visibility.rs"]
mod visibility;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::Pose,survival::{compare,Guide}};

    fn fixture(path:&str)->Guide {
        let bytes=std::fs::read(path).unwrap();
        let clip=crate::format::decode(&bytes,false).unwrap();
        Guide::new(clip.into(),[0;3],(-64,384)).unwrap()
    }

    #[test]
    fn outline_fix_continuity_and_patch() {
        let mut g=fixture("../ci/plan/FinterLab-Test.schem");
        let clip=g.view.clip.clone();
        let map=Mapping::new(Pose::new([0;3],0,false).unwrap().with_span(clip.span),true);
        let camera=Camera{eye:[0.,3.,5.],min:[0.;3],frustum:None,solid:false};
        let mut cache=Cache::default();
        let opt=Options{through:true,..Default::default()};
        // Keep the first three adjacent cells of the universal plan pending.
        g.scan(|[x,y,z],_|if y==0 && z==0 && x<3 {Mark::Missing}else{Mark::Done});
        let (lines,stats)=cache.stage(&clip,map,camera,Some(&g.view),opt,None,20);
        assert_eq!((stats.submitted,stats.sampled,lines.len()),(3,0,20));
        assert_eq!(lines.iter().filter(|l|l.to[0]-l.from[0]>2.9).count(),4);
        for (middle,count) in [(Mark::Done,24),(Mark::Wrong,28),(Mark::Missing,20)] {
            g.scan(|[x,y,z],_|if y!=0 || z!=0 || x>=3 {Mark::Done}
                else if x==1 {middle}else{Mark::Missing});
            cache.patch(&g.view,&g.changed);
            let lines=stage(&mut cache,&g,opt);
            assert_eq!(lines.len(),count);
            assert_eq!(lines.iter().filter(|l|l.color==0xffef4444).count(),if middle==Mark::Wrong {12}else{0});
        }
    }

    #[test]
    #[ignore = "one explicit Codespaces check with the existing release fixture"]
    fn large_outline_cube_24() {
        let g=fixture("../dist/FinterLab-cubo-24.schem");
        let clip=&g.view.clip;
        assert_eq!((clip.span,clip.count),([24;3],13_824));
        let map=Mapping::new(Pose::new([0;3],0,false).unwrap().with_span(clip.span),true);
        let camera=Camera{eye:[12.,12.,40.],min:[0.;3],frustum:None,solid:false};
        let mut cache=Cache::default();
        let (lines,stats)=cache.stage(clip,map,camera,Some(&g.view),Options::default(),None,4096);
        assert_eq!((stats.submitted,stats.sampled,stats.pending),(13_824,0,0));
        // Only the near face, including its interior grid lines.
        assert_eq!(lines.len(),2*25);
        assert!(lines.iter().all(|l|l.from[2]>23.99 && l.to[2]>23.99));
        // Explicit through-walls inspection retains the original lattice.
        let (lines,stats)=cache.stage(clip,map,camera,Some(&g.view),Options{through:true,..Default::default()},None,4096);
        assert_eq!((stats.submitted,stats.sampled,stats.pending),(13_824,0,0));
        // Every pair of lattice coordinates defines one continuous run.
        // Before joining, these 3*25*25*24 distinct unit edges exceed 4096.
        assert_eq!(lines.len(),3*25*25);
        let mut unique=std::collections::HashSet::new();
        for l in lines {
            let axis=(0..3).find(|&i|l.to[i]-l.from[i]>23.9).unwrap();
            let p=l.from.map(|c|c.round() as i32);
            assert_eq!(p[axis],0);
            assert!(p.iter().all(|n|(0..=24).contains(n)));
            assert!(unique.insert((axis,p)));
        }
        assert!(!cache.partial);
    }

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
            assert_eq!(lines.len(),if color.is_some(){7}else{0});
            assert!(lines.iter().all(|l|Some(l.color)==color && l.width==2. && l.depth==WorldDepth::Tested));
        }
        assert!(stage(&mut cache,&g,Options{errors:true,..opt}).is_empty());
        let missing=opt.changed(true,Change::Errors).changed(true,Change::Errors);
        assert_eq!(stage(&mut cache,&g,missing).len(),7);
        g.scan(|_,_|Mark::Wrong);
        cache.patch(&g.view,&g.changed);
        assert!(stage(&mut cache,&g,missing).is_empty());
        assert_eq!(stage(&mut cache,&g,missing.changed(true,Change::Errors)).len(),7);
        g.scan(|_,_|Mark::Missing);
        cache.patch(&g.view,&g.changed);
        g.pointed=Some(0);
        let l=stage(&mut cache,&g,Options{opacity:10,through:true,..opt})[0];
        assert_eq!((l.width,l.color>>24,l.depth),(3.,26,WorldDepth::ThroughWalls));
    }

    #[test]
    fn exact_shared_edges_and_layer_transition() {
        let clip=Blueprint::new([2,2,1],vec!["minecraft:stone".into()],vec![1,1,1,0]).unwrap();
        let mut g=Guide::new(clip.into(),[0;3],(0,2)).unwrap();
        let mut cache=Cache::default();
        let opt=Options{through:true,..Default::default()};
        assert!(!opt.advance);
        assert_eq!(stage(&mut cache,&g,opt).len(),20);
        g.change(1);
        assert_eq!(stage(&mut cache,&g,opt).len(),16);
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
    fn independent_display_switches_and_error_filter_reveal_an_enclosed_mismatch(){
        let mut opt=Options::default();
        for (change,display) in [(Change::Models,Display::Outline),(Change::Lines,Display::Hidden),
            (Change::Models,Display::Hologram),(Change::Lines,Display::Combined)] {
            opt=opt.changed(true,change);
            assert_eq!(opt.mode(true),display);
            assert_eq!(opt.mode(false),Display::Hologram);
        }
        let c=Blueprint::new([3;3],vec!["minecraft:stone".into()],vec![1;27]).unwrap();
        let mut g=Guide::new(c.into(),[0;3],(0,10)).unwrap();
        g.scan(|p,_|if p==[1;3]{Mark::Wrong}else{Mark::Missing});
        let mut cache=Cache::default();
        assert!(stage(&mut cache,&g,opt).iter().all(|l|l.color&0xffffff==COLORS[0]));
        let errors=stage(&mut cache,&g,opt.changed(true,Change::Errors));
        assert_eq!(errors.len(),9);
        assert!(errors.iter().all(|l|l.color&0xffffff==COLORS[2]));
    }
    #[test]
    fn surface_tracks_boundaries_inside_camera_filters_and_layers(){
        let span=[34,5,5];
        let c=Blueprint::new(span,vec!["minecraft:glass".into()],vec![1;850]).unwrap();
        let mut g=Guide::new(c.into(),[0;3],(-64,384)).unwrap();
        let clip=g.view.clip.clone();
        let mut cache=Cache::default();
        cache.shape(Shape::Glass,None);
        let map=Mapping::new(Pose::new([0;3],0,false).unwrap().with_span(span),true);
        let mut cam=Camera{eye:[-1.,2.,2.],min:[0.;3],frustum:None,solid:true};
        let mut opt=Options::default();
        let (lines,s)=cache.stage(&clip,map,cam,Some(&g.view),opt,None,4096);
        let shell=6+6; // the near 5x5 wall
        assert_eq!((lines.len(),s.built),(shell,3));
        let tiles=||[0,1,2];
        let saved=tiles().map(|j|cache.tiles[&j].runs.as_ptr());
        cam.eye=[15.5,2.5,2.5];
        cam.solid=false;
        opt.opacity=30;
        opt.colors[0]=0x112233;
        let (lines,s)=cache.stage(&clip,map,cam,Some(&g.view),opt,None,4096);
        assert_eq!((lines.len(),s.built),(0,0));
        assert_eq!(saved,tiles().map(|j|cache.tiles[&j].runs.as_ptr()));
        cam.eye=[50.,2.,2.];
        let p=[15,2,2];
        for mark in [Mark::Done,Mark::Wrong,Mark::Missing] {
            std::sync::Arc::make_mut(&mut g.view.marks)[index(span,p)]=mark;
            cache.patch(&g.view,&[p]);
            assert_eq!(cache.tiles.len(),1);
            assert_eq!(cache.tiles[&2].runs.as_ptr(),saved[2]);
            let (lines,s)=cache.stage(&clip,map,cam,Some(&g.view),opt,None,4096);
            assert_eq!(s.built,0);
            assert_eq!(lines.len(),shell);
            assert!(lines.iter().all(|l|l.color==0x4d112233 && l.depth==WorldDepth::Tested));
        }
        g.view.layer=Some(2);
        let (lines,_)=cache.stage(&clip,map,cam,Some(&g.view),opt,None,4096);
        assert_eq!(lines.len(),2+6);
    }
    #[test]
    fn rotated_surface_keeps_material_seams_and_omitted_regions(){
        let span=[5,5,5];
        for center in [0,1,2] {
            let mut data=vec![1;125];
            data[index(span,[2;3])]=center;
            let mut palette=vec!["minecraft:stone".into()];
            if center==2 {palette.push("minecraft:glass".into());}
            let c=Blueprint::new(span,palette,data).unwrap();
            for turn in 0..24 {
                let pose=Pose::new([10,11,12],turn,true).unwrap().with_span(span);
                let map=Mapping::new(pose,false);
                let cam=Camera{eye:[0.;3],min:pose.min.map(f64::from),frustum:None,solid:true};
                let mut cache=Cache::default();
                let (lines,s)=cache.stage(&c,map,cam,None,Options::default(),None,4096);
                assert_eq!(s.submitted,c.count);
                // Three visible 5x5 faces, sharing three ridges. Neither
                // a sealed cavity nor a buried seam can add a visible edge.
                assert_eq!(lines.len(),3*12-3);
                assert!(lines.iter().all(|l|l.color==0xff4295ff));
            }
        }
    }
    #[test]
    fn room_keeps_inner_walls_and_occludes_a_second_wall_without_models(){
        let span=[7,7,9];
        let mut cells=vec![1;441];
        for x in 1..6 {for y in 1..6 {for z in 1..6 {
            cells[index(span,[x,y,z])]=0;
        }}}
        let clip=Blueprint::new(span,vec!["minecraft:stone".into()],cells).unwrap();
        let pose=Pose::new([40,20,-60],0,false).unwrap().with_span(span);
        let mut cache=Cache::default();
        cache.shape(Shape::Full,None);
        for (offset,wall,count) in [([3.5,3.5,-4.],0.,16),([3.5,3.5,3.5],1.,60),([3.5,3.5,12.],9.,16)] {
            for solid in [false,true] {
                let min=pose.min.map(f64::from);
                let eye=std::array::from_fn(|i|min[i]+offset[i]);
                let cam=Camera{min,eye,solid,frustum:None};
                let (lines,_)=cache.stage(&clip,Mapping::new(pose,false),cam,None,Options::default(),None,4096);
                assert_eq!(lines.len(),count);
                for p in lines.iter().flat_map(|l|[l.from,l.to]){
                    let local=crate::scene::minus(p,min);
                    if wall==1. {assert!(local.iter().all(|v|(0.99..6.01).contains(v)));}
                    else {assert!((local[2]-wall).abs()<0.01);}
                }
            }
        }
    }
    #[test]
    fn separate_planes_split_occluded_runs_and_reopen_after_patch(){
        use std::sync::Arc;
        let span=[9,3,5];
        let mut cells=vec![0;135];
        for x in 0..9 {for y in 0..3 {cells[index(span,[x,y,0])]=1;}}
        for y in 0..3 {cells[index(span,[4,y,3])]=1;}
        let c=Blueprint::new(span,vec!["minecraft:stone".into()],cells).unwrap();
        let mut g=Guide::new(c.into(),[0;3],(-64,384)).unwrap();
        let map=Mapping::new(Pose::new([0;3],0,false).unwrap().with_span(span),true);
        let mut cache=Cache::default();
        let cam=Camera{eye:[4.5,1.5,7.],min:[0.;3],frustum:None,solid:false};
        for mark in [Mark::Missing,Mark::Done,Mark::Reorient,Mark::Wrong,Mark::Missing] {
            let ps=[[4,0,3],[4,1,3],[4,2,3]];
            for p in ps {Arc::make_mut(&mut g.view.marks)[index(span,p)]=mark;}
            cache.patch(&g.view,&ps);
            let (lines,_)=cache.stage(&g.view.clip,map,cam,Some(&g.view),Options::default(),None,4096);
            let crossing=lines.iter().any(|l|l.from[2]<1.1 && l.from[0]<4.5 && l.to[0]>4.5);
            assert_eq!(crossing,mark==Mark::Done);
            assert!(lines.iter().any(|l|l.from[2]<1.1 && l.from[0]<0.1));
            if let Some(rank)=kind(mark) {
                assert!(lines.iter().any(|l|l.from[2]>3.9 && l.color&0xffffff==COLORS[rank as usize]));
            }
        }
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
        let mut runs=Vec::new();
        batch.compact(&mut runs);
        assert_eq!(runs.len(),23);
        for (i,r) in runs.iter().enumerate() {
            assert!(runs[..i].iter().all(|p|p.lane!=r.lane || p.hi<=r.lo || p.lo>=r.hi));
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
