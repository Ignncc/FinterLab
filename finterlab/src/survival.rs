//! Read-only planner. The client supplies observations; no world handles or edits here.
use crate::{blueprint::{self,Blueprint},lang::Language,scene::{Pos,Pose}};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mark {
    Unknown, Missing, Wrong, Reorient, HalfSlab, PotOnly, Done, Outside,
    // Keep the per-cell mark one byte even in very large guides.
    Add1, Add2, Add3, Add4, Add5, Add6, Add7, Excess,
}

impl Mark {
    pub fn conflict(self)->bool {
        !matches!(self,Self::Unknown|Self::Missing|Self::Done|Self::Outside)
    }
    fn partial(self)->usize {
        match self {
            Self::HalfSlab|Self::PotOnly|Self::Add1=>1,Self::Add2=>2,Self::Add3=>3,Self::Add4=>4,
            Self::Add5=>5,Self::Add6=>6,Self::Add7=>7,_=>0,
        }
    }
    fn actionable(self)->bool {self==Self::Missing || self.conflict()}
}

// One counter pair per palette entry. Partial double slabs and planted pots
// each need one more item, even though their positions are still incorrect.
#[derive(Default,Clone,Copy)]
struct Pending { full:usize, partial:usize }
impl Pending {
    fn update(&mut self,old:Mark,new:Mark) {
        let full=|m|usize::from(matches!(m,Mark::Missing|Mark::Wrong|Mark::Unknown));
        self.full=self.full-full(old)+full(new);
        self.partial=self.partial-old.partial()+new.partial();
    }
}

#[derive(Default,Clone,Copy,Debug,PartialEq,Eq)]
pub struct Progress {
    pub total:usize, pub done:usize, pub wrong:usize, pub unknown:usize,
}
impl Progress {
    fn update(&mut self,old:Mark,new:Mark) {
        self.wrong=self.wrong-usize::from(old.conflict())+usize::from(new.conflict());
        for (kind,count) in [(Mark::Done,&mut self.done),
                              (Mark::Unknown,&mut self.unknown)] {
            *count=*count-usize::from(old==kind)+usize::from(new==kind);
        }
    }
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Material {
    pub id:String, pub need:usize, pub have:Option<usize>,
}
impl Material {
    pub fn missing(&self)->Option<usize>{self.have.map(|n|self.need.saturating_sub(n))}
}
pub type Inventory=BTreeMap<String,usize>;

fn base(s:&str)->&str {s.split('[').next().unwrap_or(s)}
pub(crate) fn prop<'a>(s:&'a str,key:&str)->Option<&'a str> {
    s.split_once('[')?.1.trim_end_matches(']').split(',')
        .filter_map(|v|v.split_once('=')).find(|(k,_)|*k==key).map(|(_,v)|v)
}

pub(crate) fn orientation(state:&str,lang:Language)->String {
    ["facing","axis","half","type","rotation","hinge","face","part","orientation","vertical_direction","attachment","hanging"].iter()
        .filter_map(|k|prop(state,k)).map(|v|match v {
            "x"=>lang.text("eje X","X axis"),"y"=>lang.text("eje Y","Y axis"),"z"=>lang.text("eje Z","Z axis"),
            _ if lang==Language::English=>v,
            "north"=>"norte","south"=>"sur","east"=>"este","west"=>"oeste",
            "top"|"upper"|"up"=>"arriba","bottom"|"lower"|"down"=>"abajo",
            "left"=>"izquierda","right"=>"derecha","double"=>"doble","single"=>"individual",
            "head"=>"cabecera","foot"=>"pies",
            "floor"=>"suelo","wall"=>"pared","ceiling"=>"techo",_=>v,
        }).collect::<Vec<_>>().join(" ")
}

// Compare placement, ignoring transient simulation (leaf distance, power, crop age, etc.).
const STRUCTURAL:[&str;17]=["axis","facing","half","type","part","hinge","rotation","face",
    "attachment","hanging","layers","candles","pickles","flower_amount","segment_amount",
    "orientation","vertical_direction"];
pub fn compare(expected:&str,actual:&str)->Mark {
    if expected==actual {return Mark::Done;}
    if blueprint::air(actual){return Mark::Missing;}
    let (want,found)=(base(expected),base(actual));
    if want!=found {
        return if want.starts_with("minecraft:potted_") &&
            (found=="minecraft:flower_pot" || found.starts_with("minecraft:potted_")) {
            Mark::PotOnly
        } else {Mark::Wrong};
    }
    if want.ends_with("_slab") && prop(expected,"type")==Some("double")
        && matches!(prop(actual,"type"),Some("top"|"bottom")) {return Mark::HalfSlab;}
    if want=="minecraft:snow" || want.ends_with("_candle") || want=="minecraft:candle" ||
        want=="minecraft:sea_pickle" || want=="minecraft:pink_petals" || want=="minecraft:leaf_litter" {
        let quantity=|s:&str|["layers","candles","pickles","flower_amount","segment_amount"].iter()
            .find_map(|key|prop(s,key)?.parse::<usize>().ok()).filter(|n|(1..=8).contains(n));
        if let (Some(target),Some(current))=(quantity(expected),quantity(actual)) {
            if current>target {return Mark::Excess;}
            if current<target {
                return [Mark::Add1,Mark::Add2,Mark::Add3,Mark::Add4,Mark::Add5,Mark::Add6,Mark::Add7][target-current-1];
            }
        }
    }
    // Reusable pieces are still highlighted, but don't ask for another one.
    let mut result=Mark::Done;
    for key in STRUCTURAL {
        let (a,b)=(prop(expected,key),prop(actual,key));
        if a==b {continue;}
        let orientation=match key {
            "axis"|"facing"|"rotation"|"hinge"|"face"|"orientation"|"vertical_direction"=>true,
            "half"|"type"=>matches!((a,b),(Some("top"),Some("bottom"))|(Some("bottom"),Some("top"))),
            _=>false,
        };
        if !orientation || a.is_none() || b.is_none() {return Mark::Wrong;}
        result=Mark::Reorient;
    }
    result
}

fn requirement(state:&str)->(String,usize) {
    let name=base(state);
    let Some(id)=name.strip_prefix("minecraft:") else {return (name.into(),1)};
    if prop(state,"part")==Some("head") || prop(state,"half")==Some("upper") {
        return (name.into(),0);
    }
    let quantity=if id.ends_with("_slab") && prop(state,"type")==Some("double") {2} else {
        ["layers","candles","pickles","flower_amount","segment_amount"].iter()
            .find_map(|k|prop(state,k)?.parse::<usize>().ok()).unwrap_or(1).clamp(1,8)
    };
    let item=match id {
        "redstone_wire"=>"redstone","tripwire"=>"string","wall_torch"=>"torch",
        "redstone_wall_torch"=>"redstone_torch","soul_wall_torch"=>"soul_torch",
        "cave_vines"|"cave_vines_plant"=>"glow_berries","kelp_plant"=>"kelp",
        "water"=>"water_bucket","lava"=>"lava_bucket","wheat"=>"wheat_seeds",
        "carrots"=>"carrot","potatoes"=>"potato","beetroots"=>"beetroot_seeds",
        "sweet_berry_bush"=>"sweet_berries","cocoa"=>"cocoa_beans",
        _ if id.contains("_wall_sign") || id.ends_with("_wall_banner") ||
            id.ends_with("_wall_hanging_sign")=>return (name.replace("_wall_","_"),quantity),
        _ if id.ends_with("_wall_skull")=>
            return (format!("minecraft:{}_skull",id.trim_end_matches("_wall_skull")),quantity),
        _ if id.ends_with("_wall_head")=>
            return (format!("minecraft:{}_head",id.trim_end_matches("_wall_head")),quantity),
        _=>id,
    };
    (format!("minecraft:{item}"),quantity)
}

#[derive(Clone)]
pub struct View {
    pub clip:Arc<Blueprint>,
    pub layer:Option<i32>,
    pub marks:Arc<Vec<Mark>>,
    pub selected:Option<usize>,
}
impl View {
    #[cfg(test)]
    pub fn mark(&self,pos:Pos)->Mark {self.marks[blueprint::index(self.clip.span,pos)]}
    pub fn range(&self)->std::ops::Range<usize>{
        let [w,_,d]=self.clip.span;
        let area=w as usize*d as usize;
        match self.layer {
            Some(y)=>y as usize*area..(y as usize+1)*area,
            None=>0..self.clip.data.len(),
        }
    }
}

pub struct Guide {
    pub view:View,
    pub min:Pos,
    pub total:Progress,
    layers:BTreeMap<i32,Progress>,
    pending:Vec<Pending>,
    global:usize,
    focus:usize,
    hint:Option<usize>,
    found:Option<(usize,String)>,
    errors:Vec<u64>,
    pub eye:Option<crate::scene::V>,
    pub changed:Vec<Pos>,
    pub pointed:Option<usize>,
    pub last_hit:Option<usize>,
}

pub fn arch(mut pose:Pose)->Result<Blueprint,String> {
    pose.min=[0;3];
    let span=pose.output_size();
    let mut data=vec![0;blueprint::volume(span)?];
    for (p,m) in pose.cells(){data[blueprint::index(span,p)]=(m+1) as u16;}
    Ok(Blueprint::new(span,pose.names().map(str::to_owned).to_vec(),data)?)
}

impl Guide {
    pub fn new(clip:Arc<Blueprint>,min:Pos,(floor,height):(i32,i32))->Result<Self,String>{
        let mut layers=BTreeMap::<i32,Progress>::new();
        let mut pending=vec![Pending::default();clip.palette.len()];
        let mut total=Progress::default();
        let mut marks=Vec::new();
        marks.try_reserve_exact(clip.data.len()).map_err(|_|blueprint::LIMIT)?;
        marks.resize(clip.data.len(),Mark::Outside);
        let area=clip.span[0] as usize*clip.span[2] as usize;
        for (i,&id) in clip.data.iter().enumerate() {
            if id==0 {continue;}
            let y=(i/area) as i32;
            if !(floor..floor.saturating_add(height)).contains(&(min[1]+y)){continue;}
            let layer=layers.entry(y).or_default();
            layer.total+=1;
            layer.unknown+=1;
            total.total+=1;
            pending[id as usize-1].full+=1;
            marks[i]=Mark::Unknown;
        }
        total.unknown=total.total;
        layers.keys().next().ok_or("Sin bloques dentro de la altura del mundo. Mueve el plano.")?;
        let mut errors=Vec::new();
        let words=marks.len().div_ceil(64);
        errors.try_reserve_exact(words).map_err(|_|blueprint::LIMIT)?;
        errors.resize(words,0);
        let view=View{clip,layer:None,marks:Arc::new(marks),selected:None};
        Ok(Self{view,min,total,layers,pending,global:0,focus:0,hint:None,found:None,errors,eye:None,changed:vec![],pointed:None,last_hit:None})
    }

    pub fn current(&self)->Progress {
        self.view.layer.map_or(self.total,|y|self.layers[&y])
    }
    // Show the current HUD error through a solid preview even if the model
    // budget is exhausted. Never change the user's navigation selection.
    pub fn render_view(&self,solid:bool)->View {
        let mut view=self.view.clone();
        if solid && view.selected.is_none() {
            view.selected=self.hint.filter(|&i|view.marks[i].conflict() && view.range().contains(&i));
        }
        view
    }
    pub fn layer_name(&self,lang:Language)->String {
        self.view.layer.map_or_else(||lang.text("Todas","All").into(),|y|format!("Y {}",self.min[1]+y))
    }
    pub fn change(&mut self,dir:i32){
        self.pointed=None;
        self.last_hit=None;
        self.view.layer=match (dir.signum(),self.view.layer) {
            (0,_)=>None,
            (1,Some(y))=>self.layers.range(y+1..).next().map(|(&y,_)|y).or(Some(y)),
            (_,Some(y))=>self.layers.range(..y).next_back().map(|(&y,_)|y).or(Some(y)),
            (1,None)=>self.layers.keys().next().copied(),
            (_,None)=>self.layers.keys().next_back().copied(),
        };
        self.focus=0;
        self.hint=None;
        self.view.selected=None;
        self.found=None;
    }

    pub fn completed_layer(&self,before:Progress)->bool {
        self.view.layer.is_some() && before.done<before.total && self.current().done==before.total
            && self.view.layer!=self.layers.keys().next_back().copied()
    }

    pub fn restore_layer(&mut self,layer:Option<i32>){
        // Changing build height between versions can clip a saved layer.
        // Choose all layers if it is no longer present.
        self.view.layer=layer.filter(|y|self.layers.contains_key(y));
        self.focus=0; self.hint=None; self.view.selected=None; self.found=None;
    }

    // One bit per cell. A user action skips 64 clear cells at a time without
    // rereading chunks. Mask both ends: layers need not be word aligned.
    fn find_error(&self,range:std::ops::Range<usize>,back:bool)->Option<usize> {
        if range.is_empty(){return None;}
        let mut words=range.start/64..range.end.div_ceil(64);
        let find=|word:usize| {
            let base=word*64;
            let left=range.start.saturating_sub(base);
            let right=(base+64).saturating_sub(range.end);
            let bits=self.errors[word] & (u64::MAX<<left) & (u64::MAX>>right);
            if bits==0 {return None;}
            let offset=if back {63-bits.leading_zeros()}else{bits.trailing_zeros()};
            Some(base+offset as usize)
        };
        if back {words.rev().find_map(find)}else{words.find_map(find)}
    }
    pub fn navigate(&mut self,dir:i32,lang:Language)->Result<String,String>{
        if dir==0 {
            self.view.selected=None;
            self.hint=None;
            self.found=None;
            return Ok(lang.text("Guía · Prioridad por cercanía.","Guide · Nearest first.").into());
        }
        let range=self.view.range();
        let empty=lang.text("Sin errores detectados en la vista actual.","No errors detected in this view.");
        if self.current().wrong==0 {return Err(empty.into());}
        let at=self.hint.filter(|&i|range.contains(&i) && self.view.marks[i].conflict());
        let next=if dir>0 {
            let split=at.map_or(range.start,|i|i+1);
            self.find_error(split..range.end,false).or_else(||self.find_error(range.start..split,false))
        }else{
            let split=at.unwrap_or(range.end);
            self.find_error(range.start..split,true).or_else(||self.find_error(split..range.end,true))
        }.ok_or(empty)?;
        self.view.selected=Some(next);
        self.hint=Some(next);
        self.found=None;
        Ok(self.hint(lang))
    }

    // Bound both reads and empty-cell traversal. Prioritize the visible layer
    // without losing changes on the rest of the structure.
    pub fn scan(&mut self,read:impl FnMut(Pos,&str)->Mark) {
        self.scan_priority([],0,read);
    }
    pub fn scan_priority(&mut self,targets:impl IntoIterator<Item=usize>,spent:u8,mut read:impl FnMut(Pos,&str)->Mark) {
        self.changed.clear();
        let range=self.view.range();
        // A chest can also read two neighbours on the last press and
        // again during swap/confirmation. Reserve those reads as well.
        let mut budget=192-usize::from(spent.min(13));
        for i in targets.into_iter().take(8) {
            if i>=self.view.marks.len() || self.view.selected==Some(i){continue;}
            self.walk(i..i+1,true,0,1,&mut read);
            budget-=1;
        }
        if let Some(i)=self.view.selected {
            self.walk(i..i+1,true,0,1,&mut read);
            budget-=1;
        }
        if self.view.layer.is_some() && range.len()!=self.view.clip.data.len() {
            let (used,next)=self.walk(range,true,self.focus,96,&mut read);
            self.focus=next;
            budget-=used;
        }
        self.global=self.walk(0..self.view.clip.data.len(),false,self.global,budget,&mut read).1;
    }

    fn walk(&mut self,range:std::ops::Range<usize>,focus:bool,mut cursor:usize,budget:usize,
            read:&mut impl FnMut(Pos,&str)->Mark)->(usize,usize) {
        let clip=&self.view.clip;
        let mut reads=0;
        let marks=Arc::make_mut(&mut self.view.marks);
        // Rank only observations we were going to read anyway. Keep the previous
        // winner while large layers are still being scanned, even across ticks.
        let distance=|i:usize|{
            let Some(eye)=self.eye else {return 0.};
            let rel=blueprint::local(clip.span,i);
            let delta=std::array::from_fn(|a|f64::from(self.min[a]+rel[a])+0.5-eye[a]);
            crate::scene::dot(delta,delta)
        };
        let prefer=|a:usize,b:usize,marks:&[Mark]|{
            let (left,right)=(marks[a].conflict(),marks[b].conflict());
            if left!=right {left} else {distance(a)<distance(b)}
        };
        let mut best=None;
        for _ in 0..range.len().min(8192) {
            let i=range.start+cursor;
            cursor=(cursor+1)%range.len();
            let prev=marks[i];
            if prev==Mark::Outside {continue;}
            let rel=blueprint::local(clip.span,i);
            if !focus && self.view.layer==Some(rel[1]) && range.len()>clip.span[0] as usize*clip.span[2] as usize {continue;}
            let index=usize::from(clip.data[i])-1;
            let p=std::array::from_fn(|a|self.min[a]+rel[a]);
            let new=read(p,&clip.palette[index]);
            if prev!=new {
                if prev==Mark::Done || new==Mark::Done || prev.conflict()!=new.conflict()
                    || prev==Mark::Reorient || new==Mark::Reorient {
                    self.changed.push(rel);
                }
                self.total.update(prev,new);
                self.layers.get_mut(&rel[1]).unwrap().update(prev,new);
                self.pending[index].update(prev,new);
                marks[i]=new;
                if new.conflict()!=prev.conflict() {
                    self.errors[i/64]^=1u64<<(i%64);
                }
            }
            if self.view.selected==Some(i) && !new.conflict() {
                self.view.selected=None;
                self.hint=None;
                self.found=None;
            }
            if self.hint==Some(i) && !new.actionable(){self.hint=None;}
            if self.view.layer.is_none_or(|y|y==rel[1]) && new.actionable()
                && best.is_none_or(|n|prefer(i,n,marks)){best=Some(i);}
            reads+=1;
            if reads==budget {break;}
        }
        if let Some(i)=best {
            if self.view.selected.is_none() && self.hint.is_none_or(|n|prefer(i,n,marks)){self.hint=Some(i);}
        }
        (reads,cursor)
    }

    pub fn materials(&self,inventory:Option<&Inventory>)->Vec<Material>{
        self.rows(&self.pending,inventory)
    }

    // Snapshot just the visible slice when F8 opens. No extra level reads,
    // no persistent allocation proportional to layers × palette.
    pub fn layer_materials(&self,inventory:Option<&Inventory>)->Option<Vec<Material>> {
        self.view.layer?;
        let mut pending=vec![Pending::default();self.pending.len()];
        for i in self.view.range() {
            let mark=self.view.marks[i];
            if mark==Mark::Outside {continue;}
            pending[self.view.clip.data[i] as usize-1].update(Mark::Outside,mark);
        }
        Some(self.rows(&pending,inventory))
    }

    fn rows(&self,pending:&[Pending],inventory:Option<&Inventory>)->Vec<Material>{
        let mut amounts=BTreeMap::<String,usize>::new();
        for (name,n) in self.view.clip.palette.iter().zip(pending) {
            if n.full==0 && n.partial==0 {continue;}
            if let Some(plant)=base(name).strip_prefix("minecraft:potted_") {
                let item=match plant {
                    "azalea_bush"=>"azalea","flowering_azalea_bush"=>"flowering_azalea",_=>plant,
                };
                if n.full>0 {*amounts.entry("minecraft:flower_pot".into()).or_default()+=n.full;}
                *amounts.entry(format!("minecraft:{item}")).or_default()+=n.full+n.partial;
            } else {
                let (id,units)=requirement(name);
                if units!=0 {*amounts.entry(id).or_default()+=units*n.full+n.partial;}
            }
        }
        let mut rows:Vec<_>=amounts.into_iter().map(|(id,need)|{
            let have=inventory.map(|bag|bag.get(&id).copied().unwrap_or(0));
            Material{id,need,have}
        }).collect();
        rows.sort_by_key(|r|std::cmp::Reverse((r.missing().unwrap_or(r.need),r.need)));
        rows
    }

    pub fn hint_position(&self)->Option<Pos>{
        let i=self.hint?;
        let local=blueprint::local(self.view.clip.span,i);
        Some(std::array::from_fn(|a|self.min[a]+local[a]))
    }
    pub fn record_found(&mut self,state:&str){
        if let Some(i)=self.hint {
            if !self.found.as_ref().is_some_and(|(at,name)|*at==i && name==state) {
                self.found=Some((i,state.to_owned()));
            }
        }
    }
    pub fn hint(&self,lang:Language)->String {
        let cur=self.current();
        if self.total.done==self.total.total {return lang.text("¡Plano completo! · F8 para ocultar","Plan complete! · F8 to hide").into();}
        if cur.done==cur.total {return lang.text("Capa lista · Re Pág para subir","Layer complete · PgUp to move up").into();}
        if let Some(i)=self.hint {
            let clip=&self.view.clip;
            let local=blueprint::local(clip.span,i);
            let [x,y,z]:Pos=std::array::from_fn(|a|self.min[a]+local[a]);
            let name=&clip.palette[clip.data[i] as usize-1];
            let id=base(name).trim_start_matches("minecraft:");
            let mark=self.view.marks[i];
            let verb=match mark {
                Mark::Wrong=>lang.text("Corrige","Expected"),Mark::Reorient=>lang.text("Reorienta","Reorient"),
                Mark::HalfSlab=>lang.text("Completa","Complete"),Mark::PotOnly=>lang.text("Planta","Plant"),
                Mark::Excess=>lang.text("Reduce","Reduce"),_ if mark.partial()>0=>lang.text("Añade","Add"),
                _=>lang.text("Coloca","Place"),
            };
            let item=if mark==Mark::PotOnly {id.trim_start_matches("potted_")}else{id};
            let detail=orientation(name,lang);
            let target=format!("{item} {detail}").replace('_'," ");
            let extra=match mark {
                Mark::Excess=>format!(" {} {}",lang.text("a","to"),requirement(name).1),
                Mark::Reorient|Mark::Wrong=>self.found.as_ref().filter(|(at,_)|*at==i).map(|(_,s)|{
                    let actual=if mark==Mark::Reorient {orientation(s,lang)}
                        else {base(s).trim_start_matches("minecraft:").replace('_'," ")};
                    format!(" · {} {actual}",lang.text("hay","found"))
                }).unwrap_or_default(),
                Mark::HalfSlab|Mark::PotOnly=>String::new(),
                _ if mark.partial()>0=>format!(" ×{}",mark.partial()),
                _=>String::new(),
            };
            return format!("{verb} {}{extra} · {x} {y} {z}",target.trim_end());
        }
        if cur.unknown>0 {format!("{} {}",cur.unknown,lang.text("sin verificar · Acércate al plano","unchecked · Move closer to the plan"))}
        else {lang.text("Buscando el siguiente bloque…","Looking for the next block…").into()}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{Spanish,English};
    fn guide()->Guide {
        let bp=Blueprint::new([2,3,1],vec!["minecraft:stone".into(),"minecraft:oak_slab[type=double]".into()],
            vec![1,1,0,0,2,0]).unwrap();
        Guide::new(Arc::new(bp),[-5,-60,33],(-64,384)).unwrap()
    }

    #[test]
    fn automatic_solid_outline_tracks_excess_without_changing_navigation(){
        let mut g=guide();
        let excess=compare("minecraft:candle[candles=2]","minecraft:candle[candles=3]");
        assert_eq!(excess,Mark::Excess);
        g.scan(|[x,_,_],_|if x== -4 {excess}else{Mark::Missing});
        assert_eq!(g.render_view(true).selected,Some(1));
        assert_eq!(g.render_view(false).selected,None);
        assert_eq!(g.view.selected,None);
        g.navigate(1,Spanish).unwrap();
        assert_eq!(g.render_view(false).selected,Some(1));
        g.scan(|_,_|Mark::Done);
        assert_eq!(g.render_view(true).selected,None);
    }
    #[test]
    fn error_navigation_wraps_in_layer_and_releases_on_correction_or_unload(){
        let clip=Blueprint::new([67,3,1],vec!["minecraft:stone".into()],vec![1;201]).unwrap();
        let mut g=Guide::new(Arc::new(clip),[0;3],(0,3)).unwrap();
        let wrong=|[x,y,_]:Pos,_:&str|if x==0 || x==66 || y==1 && x==61 {Mark::Wrong}else{Mark::Missing};
        g.scan(wrong);g.scan(wrong);
        g.change(1);g.change(1);
        for (dir,x) in [(-1,66),(1,0),(1,61),(1,66),(-1,61)] {
            g.navigate(dir,Spanish).unwrap();
            let mut reads=0;
            g.scan(|p,s|{reads+=1;wrong(p,s)});
            assert!(reads<=192);
            assert_eq!(g.hint_position(),Some([x,1,0]));
        }
        g.scan(|p,s|if p==[61,1,0] {Mark::Done}else{wrong(p,s)});
        assert_eq!(g.view.selected,None);
        assert_eq!(g.current().wrong,2);
        g.navigate(1,Spanish).unwrap();
        g.scan(|_,_|Mark::Unknown);
        assert!(g.navigate(-1,Spanish).is_err());
        assert_eq!(g.view.selected,None);
        g.change(0);
        g.scan(wrong);
        g.navigate(1,Spanish).unwrap();
        g.navigate(0,Spanish).unwrap();
        assert_eq!(g.view.selected,None);
        g.navigate(-1,Spanish).unwrap();
        g.change(1);
        assert_eq!(g.view.selected,None);
    }
    #[test]
    fn partial_stacks_and_actual_orientation_do_not_inflate_requirements(){
        assert_eq!(size_of::<Mark>(),1);
        let clip=Blueprint::new([2,1,1],vec!["minecraft:snow[layers=8]".into(),
            "minecraft:red_candle[candles=3]".into()],vec![1,2]).unwrap();
        let mut g=Guide::new(Arc::new(clip),[0;3],(0,1)).unwrap();
        g.scan(|p,s|compare(s,if p[0]==0 {"minecraft:snow[layers=1]"}else{"minecraft:red_candle[candles=2]"}));
        assert_eq!(g.materials(None).iter().map(|r|r.need).collect::<Vec<_>>(),[7,1]);
        assert_eq!(g.total.wrong,2);
        g.scan(|p,s|compare(s,if p[0]==0 {s}else{"minecraft:red_candle[candles=4]"}));
        assert!(g.materials(None).is_empty());
        assert!(g.hint(Spanish).contains("Reduce"));
        assert!(g.hint(English).contains("Reduce red candle to 3"));
        let log=Blueprint::new([1;3],vec!["minecraft:oak_log[axis=x]".into()],vec![1]).unwrap();
        let mut g=Guide::new(Arc::new(log),[0;3],(0,1)).unwrap();
        g.scan(|_,_|Mark::Reorient);
        g.record_found("minecraft:oak_log[axis=z]");
        assert!(g.hint(Spanish).contains("eje X · hay eje Z"));
        assert!(g.hint(English).contains("X axis · found Z axis"));
    }
    #[test]
    fn placement_break_repair_unload_and_recheck() {
        let mut g=guide();
        assert_eq!(g.total.unknown,3);
        g.scan(|p,_|match p {
            [-5,-60,33]=>Mark::Wrong,[-4,-60,33]=>Mark::Done,[-5,-58,33]=>Mark::Missing,_=>panic!(),
        });
        assert_eq!(g.total,Progress{total:3,done:1,wrong:1,unknown:0});
        assert!(g.hint(Spanish).contains("Corrige stone"));
        assert_eq!(g.current().wrong,1);
        g.scan(|_,_|Mark::Done);
        assert_eq!(g.total.done,3);
        assert!(g.materials(None).is_empty());
        g.scan(|_,_|Mark::Unknown);
        assert_eq!(g.total.unknown,3);
        assert_eq!(g.total.done,0);
        g.scan(|_,_|Mark::Missing);
        assert_eq!(g.total.unknown,0);
        assert_eq!(g.materials(None)[0].need,2);
    }

    #[test]
    fn skips_empty_layers_and_clipped_blocks() {
        let mut g=guide();
        assert_eq!(g.view.layer,None);
        assert_eq!(g.view.range(),0..6);
        assert_eq!(g.current().total,3);
        g.change(1);
        assert_eq!(g.view.range(),0..2);
        g.change(1);
        assert_eq!(g.view.range(),4..6);
        g.change(1);
        assert_eq!(g.layer_name(Spanish),"Y -58");
        g.change(-1);
        assert_eq!(g.current().total,2);
        g.change(0);
        assert_eq!(g.current().total,3);
        assert_eq!(g.view.range(),0..6);
        let mut clipped=Guide::new(g.view.clip.clone(),[0,-66,0],(-64,384)).unwrap();
        assert_eq!(clipped.total.total,1);
        clipped.scan(|p,_|{assert_eq!(p,[0,-64,0]);Mark::Done});
        assert_eq!(clipped.total.done,1);
        assert!(Guide::new(g.view.clip,[0,320,0],(-64,384)).is_err());
    }

    #[test]
    fn handles_orientation_and_transient_properties() {
        assert_eq!(compare("minecraft:stone","minecraft:cave_air"),Mark::Missing);
        assert_eq!(compare("minecraft:oak_log[axis=x]","minecraft:oak_log[axis=z]"),Mark::Reorient);
        assert_eq!(compare("a[facing=east,lit=true]","a[lit=false,facing=east]"),Mark::Done);
        assert_eq!(compare("a[type=top]","a[type=bottom]"),Mark::Reorient);
        assert_eq!(compare("a[distance=5]","a[distance=2]"),Mark::Done);
        assert_eq!(compare("minecraft:bee_nest[honey_level=1]","minecraft:beehive"),Mark::Wrong);
    }

    #[test]
    fn counts_items_once_and_sorts_shortages() {
        let g=guide();
        let bag=Inventory::from([("minecraft:stone".into(),12),("minecraft:oak_slab".into(),1)]);
        let rows=g.materials(Some(&bag));
        assert_eq!(rows[0].id,"minecraft:oak_slab");
        assert_eq!(rows[0].missing(),Some(1));
        assert_eq!(rows[1].missing(),Some(0));
        assert_eq!(requirement("minecraft:oak_door[half=upper]").1,0);
        assert_eq!(requirement("minecraft:red_bed[part=head]").1,0);
        assert_eq!(requirement("minecraft:redstone_wire[power=4]"),("minecraft:redstone".into(),1));
        assert_eq!(requirement("minecraft:oak_wall_sign").0,"minecraft:oak_sign");
        assert_eq!(requirement("minecraft:skeleton_wall_skull").0,"minecraft:skeleton_skull");
        assert_eq!(requirement("minecraft:player_wall_head").0,"minecraft:player_head");
        assert_eq!(requirement("minecraft:leaf_litter[segment_amount=3]").1,3);
    }

    #[test]
    fn near_hints_follow_the_camera_and_prefer_visible_conflicts() {
        let mut g=guide();
        g.eye=Some([-3.5,-59.5,33.5]);
        g.scan(|_,_|Mark::Missing);
        assert!(g.hint(Spanish).contains("-4 -60 33"));
        g.scan(|p,_|if p[1]==-58 {Mark::HalfSlab}else{Mark::Missing});
        assert!(g.hint(Spanish).contains("Completa oak slab doble · -5 -58 33"));
        g.change(1);
        g.scan(|p,_|if p[1]==-58 {Mark::HalfSlab}else{Mark::Missing});
        assert!(g.hint(Spanish).contains("-4 -60 33"));
        g.eye=Some([-5.,-60.,33.]);
        g.scan(|_,_|Mark::Missing);
        assert!(g.hint(Spanish).contains("-5 -60 33"));
        g.scan(|p,_|if p[0]==-5 {Mark::Done}else{Mark::Missing});
        assert!(g.hint(Spanish).contains("-4 -60 33"));
    }

    #[test]
    fn active_layer_uses_remaining_ingredients_and_the_same_inventory() {
        let bp=Blueprint::new([3,2,1],vec![
            "minecraft:oak_slab[type=double]".into(),"minecraft:potted_poppy".into(),
            "minecraft:oak_log[axis=x]".into(),"minecraft:potted_azalea_bush".into()
        ],vec![1,2,3,1,4,0]).unwrap();
        let mut g=Guide::new(Arc::new(bp),[0,64,0],(-64,384)).unwrap();
        let bag=Inventory::from([("minecraft:oak_slab".into(),1)]);
        let needs=|rows:Vec<Material>|rows.into_iter().map(|m|(m.id,m.need)).collect::<Inventory>();
        assert!(g.layer_materials(None).is_none());
        assert_eq!(needs(g.materials(None))["minecraft:flower_pot"],2);
        g.change(1);
        g.scan(|[x,y,_],s|if y==65 {Mark::Missing} else {compare(s,[
            "minecraft:oak_slab[type=top]","minecraft:flower_pot","minecraft:oak_log[axis=z]"
        ][x as usize])});
        assert_eq!(g.current().wrong,3);
        let layer=g.layer_materials(Some(&bag)).unwrap();
        assert_eq!(layer.len(),2);
        assert_eq!(layer[0].id,"minecraft:poppy");
        assert_eq!(layer[1].missing(),Some(0));
        let all=needs(g.materials(None));
        assert_eq!(all["minecraft:oak_slab"],3);
        assert_eq!(all["minecraft:flower_pot"],1);
        assert_eq!(all["minecraft:azalea"],1);
        assert!(!all.contains_key("minecraft:oak_log"));
        g.change(1);
        assert_eq!(needs(g.layer_materials(None).unwrap())["minecraft:oak_slab"],2);
        g.scan(|_,_|Mark::Done);
        assert!(g.materials(None).is_empty());
        g.scan(|_,_|Mark::Unknown);
        assert_eq!(needs(g.materials(None))["minecraft:oak_slab"],4);
        assert_eq!(g.total.unknown,5);
    }

    #[test]
    fn incomplete_and_reoriented_blocks_stay_visible_until_corrected() {
        let slab="minecraft:oak_slab[type=double]";
        assert_eq!(compare(slab,"minecraft:oak_slab[type=bottom]"),Mark::HalfSlab);
        assert_eq!(compare(slab,"minecraft:spruce_slab[type=bottom]"),Mark::Wrong);
        assert_eq!(compare("minecraft:potted_poppy","minecraft:potted_fern"),Mark::PotOnly);
        assert_eq!(compare("a[facing=east,layers=2]","a[facing=south,layers=1]"),Mark::Wrong);
        let mut g=guide();
        for (actual,need,wrong) in [("minecraft:oak_slab[type=top]",1,1),("minecraft:stone",2,1),
            ("minecraft:oak_slab[type=bottom]",1,1),(slab,0,0),("minecraft:air",2,0)] {
            g.scan(|_,expected|if expected==slab {compare(expected,actual)}else{Mark::Done});
            assert_eq!(g.total.wrong,wrong);
            assert_eq!(g.materials(None).first().map_or(0,|m|m.need),need);
        }
    }

    #[test]
    fn bounded_scans_and_demo_follow_the_displayed_transform() {
        let p=Pose::new([13,-61,30],1,true).unwrap();
        let mut g=Guide::new(Arc::new(arch(p).unwrap()),p.min,(-64,384)).unwrap();
        g.scan(|pos,name|{
            assert!(p.cells().iter().any(|&(cell,i)|cell==pos && p.names()[i]==name));
            Mark::Done
        });
        assert_eq!(g.total.done,crate::scene::COUNT);
        let bp=Blueprint::new([64,4,32],vec!["minecraft:stone".into()],vec![1;8192]).unwrap();
        let mut large=Guide::new(Arc::new(bp),[0;3],(-64,384)).unwrap();
        for _ in 0..70 {
            let mut calls=0;
            large.scan(|_,_|{calls+=1;Mark::Done});
            assert!(calls<=192);
        }
        assert_eq!(large.total.done,8192);
    }
}
