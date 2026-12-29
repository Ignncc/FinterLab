//! Incremental preflight, commit and rollback. One journal record per user action.
use crate::scene::{Operation, Pos, V};
#[cfg(test)]
use crate::scene::{MATERIALS,Pose};

const LIMIT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Unavailable(Pos), Contents(Pos), Obstacle(Pos), Overlap(Pos), Distance(Pos),
    Reverted(Pos), Incomplete(Pos), NoHistory, WrongLevel, Memory, Cancelled,
}
impl Failure {
    pub fn marker(&self) -> Option<Pos> {
        match *self {
            Self::Unavailable(p)|Self::Contents(p)|Self::Obstacle(p)|Self::Overlap(p)|Self::Distance(p)
            |Self::Reverted(p)|Self::Incomplete(p)=>Some(p),
            _=>None,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub count: usize,
    pub skipped: usize,
}

pub type Result<T> = std::result::Result<T,Failure>;

// Only an explicit, non-mutating refusal may be excluded. A stale level,
// failed readback or ambiguous write still requires rollback.
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Write { Applied, Refused, Failed }

/// The runtime boundary must refuse unknown chunks and out-of-range positions.
pub trait World<S,M=()> {
    // Snapshots are server-only. Stored only for the sparse subset of
    // positions with a live block entity, never sent back to a blueprint.
    fn metadata(&self,_:Pos,_:S)->Result<Option<M>> {Ok(None)}
    fn protected(&self,p:Pos,state:S)->Result<bool>{Ok(self.metadata(p,state)?.is_some())}
    // Return the number of stacks or loot references that could not be loaded.
    fn load_cargo(&mut self,_:Pos,cargo:&Cargo)->usize {cargo.units()}
    fn restore(&mut self,_:Pos,_:&M)->bool {false}
    fn read(&self, pos:Pos) -> Option<S>;
    fn set(&mut self, pos:Pos, state:S) -> bool;
    fn place(&mut self,pos:Pos,state:S)->Write {
        if self.set(pos,state) {Write::Applied} else {Write::Failed}
    }
    fn air(&self, state:S) -> bool;
    fn spawn(&mut self,_:&Actor)->Option<u128>{None}
    fn remove(&mut self,_:u128)->bool{false}
    fn remove_actor(&mut self,id:u128,_:&Actor)->bool{self.remove(id)}
}

#[derive(Clone, Copy)]
pub struct Bounds {
    pub player: [V;2],
    pub border: [f64;4],
    /// Inclusive lower build Y, exclusive upper build Y, from this dimension.
    pub height: [i32;2],
}

impl Bounds {
    fn inside_height(self,pos:Pos)->bool {(self.height[0]..self.height[1]).contains(&pos[1])}
    fn check(self, pos:Pos, solid:bool) -> Result<()> {
        if !self.inside_height(pos){return Err(Failure::Unavailable(pos));}
        let p=pos.map(f64::from);
        let [a,b]=self.player;
        let [x1,z1,x2,z2]=self.border;
        if !(p[0]>=x1 && p[2]>=z1 && p[0]+1.<=x2 && p[2]+1.<=z2) {
            return Err(Failure::Unavailable(pos));
        }
        let mut distance=0.;
        for i in 0..3 {
            let d=p[i]+0.5-(a[i]+b[i])*0.5;
            distance+=d*d;
        }
        if !distance.is_finite() {return Err(Failure::Distance(pos));}
        if solid && (0..3).all(|i| p[i]<b[i] && p[i]+1.>a[i]) {
            return Err(Failure::Overlap(pos));
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Change<S> { pos:Pos, before:S, after:S }

use crate::blueprint::{Actor,Cargo};
#[derive(Clone)]
struct Instance { spec:Actor, uuid:Option<u128>, clipped:bool }
type Snapshots<M>=std::collections::BTreeMap<Pos,M>;
struct Entry<S,L,M> { level:L, metadata:Snapshots<M>, previous:Snapshots<M>, changes:Vec<Change<S>>, actors:Vec<Instance> }

pub struct History<S,L,M=()> {
    done:Vec<Entry<S,L,M>>,
    undone:Vec<Entry<S,L,M>>,
}
impl<S,L,M> Default for History<S,L,M> {
    fn default()->Self {Self{done:Vec::new(),undone:Vec::new()}}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Phase { Scan, Entities, Write, Spawn, Rollback }
pub struct Task<S,L,M> {
    pub op:Operation,
    pub level:L,
    blocks:Vec<(Pos,S)>,
    scan_total:usize,
    actors:Vec<Instance>,
    phase:Phase,
    cursor:usize,
    attempted:usize,
    pub rejected:usize,
    changes:Vec<Change<S>>,
    applied:Vec<Instance>,
    metadata:Snapshots<M>,
    previous:Snapshots<M>,
    pub overlay:bool,
    pub replaced:usize,
    pub protected:usize,
    pub outside:usize,
    pub cargo:Snapshots<Cargo>,
    pub omitted:usize,
    pub loaded:usize,
    failed:Option<Pos>,
    partial:bool,
    pub actor_count:usize,
    pub actor_skipped:usize,
    skipped:usize,
}
impl<S:Copy+Eq,L:Copy+Eq,M:PartialEq> Task<S,L,M> {
    pub fn new(history:&History<S,L,M>,op:Operation,level:L,blocks:Vec<(Pos,S)>,actors:Vec<Actor>)->Result<Self> {
        let mut scan_total=blocks.len();
        let actors=if matches!(op,Operation::Undo|Operation::Redo){
            let e=history.source(op)?;
            if e.level!=level{return Err(Failure::WrongLevel);}
            scan_total=e.changes.len();
            e.actors.clone()
        }else{actors.into_iter().map(|spec|Instance{spec,uuid:None,clipped:false}).collect()};
        Ok(Self{op,level,blocks,scan_total,actors,phase:Phase::Scan,cursor:0,changes:vec![],applied:vec![],metadata:Snapshots::new(),
            previous:Snapshots::new(),overlay:false,replaced:0,protected:0,outside:0,cargo:Snapshots::new(),
            attempted:0,rejected:0,omitted:0,loaded:0,failed:None,partial:false,actor_count:0,actor_skipped:0,skipped:0})
    }
    // A cursor is only reported at a tick boundary, after readback and
    // metadata checks. During scan the denominator is still provisional.
    pub fn progress(&self)->(Phase,usize,usize){
        match self.phase {
            Phase::Scan=>(self.phase,self.cursor,self.scan_total),
            Phase::Entities=>(self.phase,0,self.changes.len()),
            Phase::Write=>(self.phase,self.cursor,self.changes.len()-self.attempted+self.cursor),
            Phase::Rollback=>(self.phase,self.cursor,self.changes.len()),
            Phase::Spawn=>(self.phase,self.changes.len(),self.changes.len()),
        }
    }
    pub fn cancel(&mut self)->bool {
        if self.op!=Operation::Place || !self.applied.is_empty() || self.phase==Phase::Rollback {return false;}
        self.cursor=match self.phase {
            Phase::Write=>self.cursor,
            Phase::Spawn=>self.changes.len(),
            _=>0,
        };
        self.phase=Phase::Rollback;
        true
    }
    #[allow(dead_code)] // Used by the standalone plan verifier and unit tests.
    pub fn step(&mut self,h:&mut History<S,L,M>,w:&mut impl World<S,M>,bounds:Bounds,budget:usize)
        ->Result<Option<Outcome>>
    {
        self.step_reporting(h,w,bounds,budget,|_|{})
    }
    // `retire` removes a position from the pending preview. A preflight
    // exclusion is never added to the number of successful writes.
    pub fn step_reporting(&mut self,h:&mut History<S,L,M>,w:&mut impl World<S,M>,bounds:Bounds,budget:usize,
                          mut retire:impl FnMut(Pos))
        ->Result<Option<Outcome>>
    {
        let replay=matches!(self.op,Operation::Undo|Operation::Redo);
        let mut left=budget;
        loop {
            match self.phase {
                Phase::Scan=>{
                    let old=if replay {Some(h.source(self.op)?)}else{None};
                    let len=old.map_or(self.blocks.len(),|e|e.changes.len());
                    while self.cursor<len {
                        if left==0{return Ok(None);}
                        left-=1;
                        let i=self.cursor;self.cursor+=1;
                        let (pos,after)=match old {
                            Some(entry)=>{let c=entry.changes[i];(c.pos,c.before)}
                            None=>self.blocks[i],
                        };
                        // A known void cell is never a failed read or write. Only
                        // fresh placements can clip; history must stay retryable.
                        if !replay && !bounds.inside_height(pos) {
                            self.outside+=1;self.skipped+=1;
                            if self.op==Operation::Place {retire(pos);}
                            if let Some(c)=self.cargo.get(&pos){self.omitted+=c.units();}
                            continue;
                        }
                        bounds.check(pos,false)?;
                        let before=w.read(pos).ok_or(Failure::Unavailable(pos))?;
                        if let Some(e)=old {
                            if before!=e.changes[i].after {self.skipped+=1;continue;}
                            let data=w.metadata(pos,before)?;
                            if data.as_ref()!=e.metadata.get(&pos) {return Err(Failure::Contents(pos));}
                            if let Some(content)=data {self.previous.insert(pos,content);}
                        } else {
                            if before==after {
                                if self.op==Operation::Place {retire(pos);}
                                if let Some(c)=self.cargo.get(&pos){self.omitted+=c.units();}
                                self.skipped+=1;continue;
                            }
                            if !w.air(before) {
                                if !self.overlay {return Err(Failure::Obstacle(pos));}
                                if w.protected(pos,before)? {
                                    if self.op==Operation::Place {retire(pos);}
                                    if let Some(c)=self.cargo.get(&pos){self.omitted+=c.units();}
                                    self.skipped+=1;self.protected+=1;continue;
                                }
                                self.replaced+=1;
                            }
                        }
                        bounds.check(pos,!w.air(after))?;
                        if self.changes.try_reserve(1).is_err(){return Err(Failure::Memory);}
                        self.changes.push(Change{pos,before,after});
                    }
                    self.blocks=vec![];
                    self.phase=Phase::Entities;self.cursor=0;
                }
                Phase::Entities=>{
                    while self.cursor<self.actors.len() {
                        if left==0{return Ok(None);}
                        left-=1;
                        let spec=&self.actors[self.cursor].spec;
                        let pos=spec.pos.map(|n|n.floor() as i32);
                        let anchor=spec.anchor();
                        if !replay && (!bounds.inside_height(pos) || anchor.is_some_and(|p|!bounds.inside_height(p))) {
                            self.actors[self.cursor].clipped=true;
                            self.actor_skipped+=1;self.cursor+=1;continue;
                        }
                        bounds.check(pos,false)?;
                        w.read(pos).ok_or(Failure::Unavailable(pos))?;
                        if let Some(a)=anchor {
                            bounds.check(a,false)?;
                            w.read(a).ok_or(Failure::Unavailable(a))?;
                        }
                        self.cursor+=1;
                    }
                    if self.op==Operation::Check {
                        self.actor_count=self.actors.len()-self.actor_skipped;
                        return Ok(Some(Outcome{count:self.changes.len(),skipped:self.skipped}));
                    }
                    self.phase=Phase::Write;self.cursor=0;
                }
                Phase::Write=>{
                    // Compact in order: the prefix up to cursor is the only
                    // journal used by cancel, rollback and eventual history.
                    while self.attempted<self.changes.len() {
                        if left==0{return Ok(None);}
                        left=left.saturating_sub(4);
                        let c=self.changes[self.attempted];
                        // Never roll back an unrelated edit made between ticks.
                        if bounds.check(c.pos,!w.air(c.after)).is_err() || w.read(c.pos)!=Some(c.before)
                            || (!replay && !w.air(c.before) && !matches!(w.protected(c.pos,c.before),Ok(false)))
                            || (replay && !matches!(w.metadata(c.pos,c.before),
                                Ok(ref current) if current.as_ref()==h.source(self.op)?.metadata.get(&c.pos))) {
                            self.failed=Some(c.pos);break;
                        }
                        let result=w.place(c.pos,c.after);
                        self.attempted+=1;
                        if result==Write::Refused {
                            if w.read(c.pos)!=Some(c.before) {self.partial=true;self.failed=Some(c.pos);break;}
                            if replay {self.failed=Some(c.pos);break;}
                            self.rejected+=1;
                            if !w.air(c.before) {self.replaced-=1;}
                            if let Some(data)=self.cargo.get(&c.pos){self.omitted+=data.units();}
                            retire(c.pos);
                            continue;
                        }
                        if self.cursor!=self.attempted-1 {self.changes[self.cursor]=c;}
                        self.cursor+=1;
                        if result!=Write::Applied || w.read(c.pos)!=Some(c.after) {
                            self.failed=Some(c.pos);break;
                        }
                        if replay {
                            if let Some(data)=h.source(self.op)?.previous.get(&c.pos) {
                                left=left.saturating_sub(96);
                                if !w.restore(c.pos,data){self.failed=Some(c.pos);}
                            }
                        } else if let Some(cargo)=self.cargo.get(&c.pos) {
                            left=left.saturating_sub(128+cargo.units()*16);
                            let lost=w.load_cargo(c.pos,cargo).min(cargo.units());
                            self.omitted+=lost;
                            self.loaded+=cargo.units()-lost;
                        }
                        match w.metadata(c.pos,c.after) {
                            Ok(current)=>{
                                if replay && current.as_ref()!=h.source(self.op)?.previous.get(&c.pos) {
                                    self.failed=Some(c.pos);
                                }
                                if let Some(data)=current {self.metadata.insert(c.pos,data);}
                            }
                            Err(_)=>{self.failed=Some(c.pos);break;}
                        }
                        if self.failed.is_some(){break;}
                        if self.op==Operation::Place {retire(c.pos);}
                    }
                    self.changes.truncate(self.cursor);
                    if self.failed.is_some(){self.phase=Phase::Rollback;continue;}
                    self.phase=Phase::Spawn;self.cursor=0;
                }
                Phase::Rollback=>{
                    while self.cursor>0 {
                        if left==0{return Ok(None);}
                        left=left.saturating_sub(4);self.cursor-=1;
                        let c=self.changes[self.cursor];
                        match w.read(c.pos) {
                            Some(v) if v==c.before=>{},
                            Some(v) if v==c.after && matches!(w.metadata(c.pos,v),
                                Ok(ref current) if current.as_ref()==self.metadata.get(&c.pos))=>{
                                let reset=w.set(c.pos,c.before) && w.read(c.pos)==Some(c.before);
                                let prior=self.previous.get(&c.pos);
                                self.partial|= !reset || prior.is_some_and(|data|!w.restore(c.pos,data))
                                    || !matches!(w.metadata(c.pos,c.before),Ok(ref m) if m.as_ref()==prior);
                            }
                            _=>self.partial=true,
                        }
                        if self.partial && self.failed.is_none(){self.failed=Some(c.pos);}
                    }
                    let Some(p)=self.failed else{return Err(Failure::Cancelled);};
                    return Err(if self.partial {Failure::Incomplete(p)}else{Failure::Reverted(p)});
                }
                Phase::Spawn=>{
                    while self.cursor<self.actors.len() {
                        if left==0{return Ok(None);}
                        left=left.saturating_sub(128);
                        let mut a=self.actors[self.cursor].clone();
                        self.cursor+=1;
                        if a.clipped {continue;}
                        if self.op==Operation::Undo {
                            if !a.uuid.take().is_some_and(|uuid|w.remove_actor(uuid,&a.spec)) {self.actor_skipped+=1;continue;}
                        }else{
                            let Some(uuid)=w.spawn(&a.spec) else {self.actor_skipped+=1;continue;};
                            a.uuid=Some(uuid);
                        }
                        self.applied.push(a);
                    }
                    self.actor_count=self.applied.len();
                    let count=self.changes.len();
                    if replay {h.stack(self.op).pop();}
                    if count+self.actor_count>0 {
                        if self.op==Operation::Place {h.undone.clear();}
                        let dest=if self.op==Operation::Undo {&mut h.undone}else{&mut h.done};
                        if dest.len()==LIMIT {dest.remove(0);}
                        dest.push(Entry{level:self.level,metadata:std::mem::take(&mut self.metadata),
                            previous:std::mem::take(&mut self.previous),
                            changes:std::mem::take(&mut self.changes),
                            actors:std::mem::take(&mut self.applied)});
                    }
                    return Ok(Some(Outcome{count,skipped:self.skipped}));
                }
            }
        }
    }
}
impl<S:Copy+Eq,L:Copy+Eq,M:PartialEq> History<S,L,M> {
    fn stack(&mut self,op:Operation)->&mut Vec<Entry<S,L,M>> {
        if op==Operation::Undo {&mut self.done}else{&mut self.undone}
    }
    fn source(&self,op:Operation)->Result<&Entry<S,L,M>> {
        let stack=if op==Operation::Undo {&self.done}else{&self.undone};
        stack.last().ok_or(Failure::NoHistory)
    }
    #[cfg(test)]
    fn arch(&mut self,w:&mut impl World<S,M>,b:Bounds,l:L,p:Pose,pal:[S;MATERIALS],commit:bool)->Result<Outcome>{
        self.place(w,b,l,&p.cells().map(|(pos,i)|(pos,pal[i])),commit)
    }
    #[cfg(test)]
    fn place(&mut self,w:&mut impl World<S,M>,b:Bounds,l:L,blocks:&[(Pos,S)],commit:bool)->Result<Outcome>{
        let op=if commit{Operation::Place}else{Operation::Check};
        Ok(Task::new(self,op,l,blocks.to_vec(),vec![])?.step(self,w,b,usize::MAX)?.unwrap())
    }
    #[cfg(test)]
    fn replay(&mut self,w:&mut impl World<S,M>,b:Bounds,l:L,op:Operation)->Result<Outcome>{
        Ok(Task::new(self,op,l,vec![],vec![])?.step(self,w,b,usize::MAX)?.unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    #[derive(Default)]
    struct Map {
        data:BTreeMap<Pos,u8>, missing:Option<Pos>, writes:usize, fail:Vec<usize>,
        pretend:Option<usize>,
    }
    impl World<u8> for Map {
        fn air(&self,s:u8)->bool {s==0 || s==9}
        fn read(&self,p:Pos)->Option<u8> {
            (self.missing!=Some(p)).then(||*self.data.get(&p).unwrap_or(&0))
        }
        fn set(&mut self,p:Pos,s:u8)->bool {
            self.writes+=1;
            if self.fail.contains(&self.writes) {return false;}
            if self.pretend==Some(self.writes) {return true;}
            if s==0 {self.data.remove(&p);} else {self.data.insert(p,s);}
            true
        }
    }
    type Journal=History<u8,u8>;
    const B:Bounds=Bounds{player:[[25.2,-60.,7.1],[25.8,-58.2,7.7]],border:[-300.,-300.,300.,300.],height:[-64,320]};
    const PAL:[u8;5]=[1,2,3,4,5];
    fn pose()->Pose {Pose::new([26,-60,14],0,false).unwrap()}

    #[test]
    fn placement_progress_excludes_skips_and_cancel_rolls_back_only_confirmed_cells(){
        for budget in [1,5,9] {
            let mut w=Map::default();
            let mut h=Journal::default();
            w.data.insert([0,0,0],1);
            let mut t=Task::new(&h,Operation::Place,0,
                vec![([0,0,0],1),([0,400,0],1),([1,0,0],1),([2,0,0],1),([3,0,0],1)],vec![]).unwrap();
            let mut retired=vec![];
            assert_eq!(t.step_reporting(&mut h,&mut w,B,budget,|p|retired.push(p)),Ok(None));
            assert_eq!(retired.len(),if budget==1 {1}else if budget==5 {2}else{3});
            if budget==9 {assert_eq!(t.progress(),(Phase::Write,1,3));}
            assert!(t.cancel());
            assert_eq!(t.step(&mut h,&mut w,B,4),Err(Failure::Cancelled));
            assert_eq!(w.data.len(),1);
            assert_eq!(w.read([0,0,0]),Some(1));
            assert!(h.done.is_empty() && h.undone.is_empty());
        }
    }

    #[test]
    fn unconfirmed_writes_never_retire_and_cancellation_keeps_foreign_edits(){
        for rejected in [true,false] {
            let mut w=Map::default();
            let mut h=Journal::default();
            if rejected {w.pretend=Some(1);}
            let mut t=Task::new(&h,Operation::Place,0,vec![([0;3],1),([1;3],1)],vec![]).unwrap();
            let mut retired=vec![];
            assert_eq!(t.step_reporting(&mut h,&mut w,B,6,|p|retired.push(p)),Ok(None));
            if rejected {
                assert!(retired.is_empty());
                assert!(!t.cancel());
                assert_eq!(t.step(&mut h,&mut w,B,4),Err(Failure::Reverted([0;3])));
            } else {
                assert_eq!(retired,[[0;3]]);
                assert!(t.cancel());
                w.data.insert([0;3],2);
                assert_eq!(t.step(&mut h,&mut w,B,4),Err(Failure::Incomplete([0;3])));
                assert_eq!(w.read([0;3]),Some(2));
            }
            assert!(h.done.is_empty());
        }
    }

    #[test]
    fn check_is_read_only_and_all_48_poses_round_trip() {
        for turn in 0..24 {for flip in [false,true] {
            let p=Pose::new([26,-60,14],turn,flip).unwrap();
            let mut w=Map::default();
            let mut h=Journal::default();
            assert_eq!(h.arch(&mut w,B,1,p,PAL,false).unwrap().count,15);
            assert!(h.done.is_empty() && w.writes==0);
            assert_eq!(h.arch(&mut w,B,1,p,PAL,true).unwrap().count,15);
            for (q,m,_) in p.blocks() { assert_eq!(w.read(q.map(|v|v as i32)),Some(PAL[m])); }
            let built=w.data.clone();
            assert_eq!(built.len(),15);
            assert_eq!(h.arch(&mut w,B,1,p,PAL,true).unwrap().count,0);
            assert_eq!(h.done.len(),1);
            h.replay(&mut w,B,1,Operation::Undo).unwrap();
            assert!(w.data.is_empty());
            h.replay(&mut w,B,1,Operation::Redo).unwrap();
            assert_eq!(w.data,built);
        }}
    }
    #[test]
    fn dirt_at_last_cell_and_unloaded_chunks_prevent_all_writes() {
        let mut w=Map::default();
        let mut h=Journal::default();
        let last=pose().cells()[14].0;
        w.data.insert(last,77);
        for commit in [false,true] {
            assert_eq!(h.arch(&mut w,B,1,pose(),PAL,commit),Err(Failure::Obstacle(last)));
        }
        w.missing=Some(last);
        assert_eq!(h.arch(&mut w,B,1,pose(),PAL,true),Err(Failure::Unavailable(last)));
        assert!(h.done.is_empty() && w.writes==0);
    }
    #[test]
    fn clips_void_at_both_build_limits_and_replays_only_written_cells(){
        let mut h=Journal::default();
        let b=Bounds{height:[-32,96],..B};
        let blocks=vec![([0,-33,0],1),([0,-32,0],2),([0,95,0],3),([0,96,0],4)];
        let mut w=Map{missing:Some([0,-33,0]),..Map::default()};
        w.data.insert([0,95,0],7);
        let initial=w.data.clone();
        for op in [Operation::Check,Operation::Place]{
            let mut t=Task::new(&h,op,1,blocks.clone(),vec![]).unwrap();
            t.overlay=true;
            let outcome=loop {
                if let Some(v)=t.step(&mut h,&mut w,b,1).unwrap(){break v;}
            };
            assert_eq!(outcome,Outcome{count:2,skipped:2});
            assert_eq!(t.outside,2);
            assert_eq!(t.replaced,1);
            if op==Operation::Check {assert_eq!(w.data,initial);assert_eq!(w.writes,0);}
        }
        assert_eq!(w.data,BTreeMap::from([([0,-32,0],2),([0,95,0],3)]));
        assert_eq!(h.replay(&mut w,b,1,Operation::Undo).unwrap().count,2);
        assert_eq!(w.data,initial);
        assert_eq!(h.replay(&mut w,b,1,Operation::Redo).unwrap().count,2);
        assert_eq!(w.data,BTreeMap::from([([0,-32,0],2),([0,95,0],3)]));
        assert_eq!(w.writes,6);
    }
    #[test]
    fn empty_clipped_placement_creates_no_history_and_missing_chunk_still_aborts(){
        let mut h=Journal::default();
        let mut w=Map{missing:Some([0,0,0]),..Map::default()};
        assert_eq!(h.place(&mut w,B,1,&[([0,-65,0],1),([0,320,0],2)],true),
            Ok(Outcome{count:0,skipped:2}));
        assert_eq!(h.place(&mut w,B,1,&[([0,-65,0],1),([0,1,0],2),([0,0,0],3)],true),
            Err(Failure::Unavailable([0,0,0])));
        assert!(w.data.is_empty() && h.done.is_empty() && w.writes==0);
    }
    #[test]
    fn entities_outside_build_height_never_spawn_or_enter_history(){
        struct MapWithActors(Vec<(u128,Actor)>,u128);
        impl World<u8> for MapWithActors{
            fn read(&self,p:Pos)->Option<u8>{assert!((-64..320).contains(&p[1]));Some(0)}
            fn set(&mut self,_:Pos,_:u8)->bool{panic!("unexpected block")}
            fn air(&self,v:u8)->bool{v==0}
            fn spawn(&mut self,a:&Actor)->Option<u128>{
                assert!((-64.0..320.0).contains(&a.pos[1]));
                self.1+=1;self.0.push((self.1,a.clone()));Some(self.1)
            }
            fn remove(&mut self,id:u128)->bool{
                let old=self.0.len();self.0.retain(|a|a.0!=id);self.0.len()!=old
            }
        }
        let actors=vec![-64.1,-64.,319.9,320.].into_iter().map(|y|Actor{
            kind:"minecraft:pig".into(),pos:[0.,y,0.],rot:[0.;2],flags:0,dye:None,pose:None,detail:None,
        }).collect::<Vec<_>>();
        let mut w=MapWithActors(vec![],0);
        let mut h=Journal::default();
        for op in [Operation::Check,Operation::Place]{
            let mut t=Task::new(&h,op,1,vec![],actors.clone()).unwrap();
            assert!(t.step(&mut h,&mut w,B,500).unwrap().is_some());
            assert_eq!((t.actor_count,t.actor_skipped),(2,2));
        }
        assert_eq!(w.0.len(),2);
        assert_eq!(h.done[0].actors.len(),2);
        h.replay(&mut w,B,1,Operation::Undo).unwrap();
        assert!(w.0.is_empty());
        h.replay(&mut w,B,1,Operation::Redo).unwrap();
        assert_eq!(w.0.len(),2);
    }
    #[test]
    fn matching_blocks_holes_and_alternate_air_are_preserved() {
        let mut w=Map::default();
        let mut h=Journal::default();
        w.data.insert(pose().cells()[0].0,PAL[3]);
        w.data.insert(pose().cells()[1].0,9);
        w.data.insert([28,-59,15],77);
        let start=w.data.clone();
        assert_eq!(h.arch(&mut w,B,1,pose(),PAL,true).unwrap().count,14);
        assert_eq!(w.data[&[28,-59,15]],77);
        h.replay(&mut w,B,1,Operation::Undo).unwrap();
        assert_eq!(w.data,start);
    }
    #[test]
    fn stale_dimension_or_body_intersection_cannot_consume_history() {
        let mut w=Map::default();
        let mut h=Journal::default();
        let hit=Bounds{player:[[25.8,-60.,14.],[26.4,-58.,14.6]],..B};
        assert!(matches!(h.arch(&mut w,hit,1,pose(),PAL,true),Err(Failure::Overlap(_))));
        h.arch(&mut w,B,1,pose(),PAL,true).unwrap();
        assert_eq!(h.replay(&mut w,B,2,Operation::Undo),Err(Failure::WrongLevel));
        h.replay(&mut w,B,1,Operation::Undo).unwrap();
        assert!(matches!(h.replay(&mut w,hit,1,Operation::Redo),Err(Failure::Overlap(_))));
        assert_eq!(h.replay(&mut w,B,1,Operation::Redo).unwrap().count,15);
    }
    #[test]
    fn blocked_border_distance_and_bad_bounds_keep_the_map_clean() {
        let mut w=Map::default();
        let mut h=Journal::default();
        for b in [Bounds{border:[0.,0.,30.,50.],..B},
                  Bounds{player:[[f64::NAN;3];2],..B}] {
            assert!(h.arch(&mut w,b,1,pose(),PAL,true).is_err());
        }
        assert_eq!(w.writes,0);
    }
    #[test]
    fn later_changes_are_skipped_on_undo_and_never_claimed_on_redo() {
        let mut w=Map::default();
        let mut h=Journal::default();
        h.arch(&mut w,B,1,pose(),PAL,true).unwrap();
        let a=pose().cells()[0].0;
        w.data.insert(a,99);
        assert_eq!(h.replay(&mut w,B,1,Operation::Undo),Ok(Outcome{count:14,skipped:1}));
        let b=pose().cells()[1].0;
        w.data.insert(b,77);
        assert_eq!(h.replay(&mut w,B,1,Operation::Redo),Ok(Outcome{count:13,skipped:1}));
        h.replay(&mut w,B,1,Operation::Undo).unwrap();
        assert_eq!(w.data,BTreeMap::from([(a,99),(b,77)]));
    }
    #[test]
    fn rollback_at_every_block_and_no_history_on_failure() {
        for i in 1..=15 {
            let mut w=Map{fail:vec![i],..Map::default()};
            let mut h=Journal::default();
            assert!(matches!(h.arch(&mut w,B,1,pose(),PAL,true),Err(Failure::Reverted(_))));
            assert!(w.data.is_empty() && h.done.is_empty());
        }
    }
    #[test]
    fn detects_false_success_and_partial_recovery() {
        let mut w=Map{pretend:Some(10),..Map::default()};
        let mut h=Journal::default();
        assert!(matches!(h.arch(&mut w,B,1,pose(),PAL,true),Err(Failure::Reverted(_))));
        assert!(w.data.is_empty());
        w.fail=vec![w.writes+5,w.writes+6];
        assert!(matches!(h.arch(&mut w,B,1,pose(),PAL,true),Err(Failure::Incomplete(_))));
        assert_eq!(w.data.len(),1);
        assert!(h.done.is_empty());
    }
    #[test]
    fn failed_undo_is_retryable_and_new_edits_expire_redo() {
        let mut w=Map::default();
        let mut h=Journal::default();
        h.arch(&mut w,B,1,pose(),PAL,true).unwrap();
        let snapshot=w.data.clone();
        w.fail.push(19);
        assert!(matches!(h.replay(&mut w,B,1,Operation::Undo),Err(Failure::Reverted(_))));
        assert_eq!(w.data,snapshot);
        h.replay(&mut w,B,1,Operation::Undo).unwrap();
        h.arch(&mut w,B,1,pose(),PAL,false).unwrap();
        assert_eq!(h.undone.len(),1);
        h.arch(&mut w,B,1,pose(),PAL,true).unwrap();
        assert_eq!(h.replay(&mut w,B,1,Operation::Redo),Err(Failure::NoHistory));
    }
    #[test]
    fn history_is_bounded() {
        let mut w=Map::default();
        let mut h=Journal::default();
        for z in (14..50).step_by(4) {
            h.arch(&mut w,B,1,Pose::new([26,-60,z],0,false).unwrap(),PAL,true).unwrap();
        }
        assert_eq!(h.done.len(),LIMIT);
        for _ in 0..LIMIT {h.replay(&mut w,B,1,Operation::Undo).unwrap();}
        assert_eq!(w.data.len(),15);
    }

    #[test]
    fn largest_clip_preserves_existing_blocks_and_holes_after_rotate_and_replay() {
        let c=crate::blueprint::Blueprint::new([16,8,16],vec!["minecraft:stone".into()],
            (0..2048).map(|i|(i%2) as u16).collect()).unwrap();
        for turn in 0..24 {
            let p=Pose::new([26,-60,14],turn,true).unwrap().with_span(c.span);
            let blocks=c.cells(p).map(|(pos,_)|(pos,1)).collect::<Vec<_>>();
            let mut w=Map::default();
            w.data.insert(p.remap([0,0,0]),8);
            w.data.insert(blocks[0].0,1);
            let initial=w.data.clone();
            let mut h=Journal::default();
            let check=h.place(&mut w,B,1,&blocks,false).unwrap();
            assert_eq!(check,Outcome{count:1023,skipped:1});
            assert_eq!(w.writes,0);
            assert_eq!(h.place(&mut w,B,1,&blocks,true).unwrap(),check);
            let placed=w.data.clone();
            assert_eq!(placed.len(),1025);
            h.replay(&mut w,B,1,Operation::Undo).unwrap();
            assert_eq!(w.data,initial);
            h.replay(&mut w,B,1,Operation::Redo).unwrap();
            assert_eq!(w.data,placed);
        }
    }

    #[test]
    fn many_ticks_form_one_edit_with_no_partial_write_on_late_obstacle() {
        let mut h=Journal::default();
        let mut w=Map::default();
        let blocks=(0..20000).map(|i|([i%200,63,i/200],1)).collect::<Vec<_>>();
        w.data.insert(blocks.last().unwrap().0,9);
        let initial=w.data.clone();
        let run=|w:&mut Map,h:&mut Journal,op:Operation|{
            let mut task=Task::new(h,op,1,blocks.clone(),vec![]).unwrap();
            let mut ticks=0;
            loop {
                let before=w.writes;
                let x=task.step(h,w,B,137);
                assert!(w.writes-before<=35);
                ticks+=1;
                if !matches!(x,Ok(None)){assert!(ticks>100);return x;}
                assert!(ticks<3000);
            }
        };
        w.data.insert(blocks.last().unwrap().0,3);
        assert!(matches!(run(&mut w,&mut h,Operation::Place),Err(Failure::Obstacle(_))));
        assert_eq!(w.writes,0);
        w.data=initial.clone();
        w.fail=vec![7001];
        assert!(matches!(run(&mut w,&mut h,Operation::Place),Err(Failure::Reverted(_))));
        assert_eq!(w.data,initial);
        run(&mut w,&mut h,Operation::Place).unwrap();
        assert_eq!((w.data.len(),h.done.len()),(20000,1));
        run(&mut w,&mut h,Operation::Undo).unwrap();
        assert_eq!(w.data,initial);
        run(&mut w,&mut h,Operation::Redo).unwrap();
        assert_eq!(w.data.len(),20000);
    }
    #[test]
    fn changed_cart_skipped_by_undo_is_not_duplicated_on_redo(){
        use crate::blueprint::{Decoration,Stack};
        #[derive(Default)]
        struct Carts {next:u128,live:BTreeMap<u128,Actor>}
        impl World<u8> for Carts {
            fn read(&self,_:Pos)->Option<u8>{Some(0)}
            fn air(&self,v:u8)->bool{v==0}
            fn set(&mut self,_:Pos,_:u8)->bool{panic!("entity-only test")}
            fn spawn(&mut self,a:&Actor)->Option<u128>{
                self.next+=1;
                self.live.insert(self.next,a.clone());
                Some(self.next)
            }
            fn remove_actor(&mut self,id:u128,a:&Actor)->bool{
                if self.live.get(&id)!=Some(a){return false;}
                self.live.remove(&id).is_some()
            }
        }
        let cart=|x|Actor{kind:"minecraft:hopper_minecart".into(),pos:[x,1.,0.],rot:[0.;2],flags:0,
            dye:None,pose:None,detail:Some(Decoration::Minecart{name:None,
                items:vec![Stack{slot:4,id:"minecraft:stone".into(),count:3}]})};
        let mut w=Carts::default();
        let mut h=Journal::default();
        let mut place=Task::new(&h,Operation::Place,1,vec![],vec![cart(1.),cart(2.)]).unwrap();
        assert!(place.step(&mut h,&mut w,B,500).unwrap().is_some());
        let mut changed=cart(1.);
        if let Some(Decoration::Minecart{items,..})=&mut changed.detail {items[0].count=2;}
        w.live.insert(1,changed.clone());
        let mut undo=Task::new(&h,Operation::Undo,1,vec![],vec![]).unwrap();
        assert!(undo.step(&mut h,&mut w,B,500).unwrap().is_some());
        assert_eq!((undo.actor_count,undo.actor_skipped),(1,1));
        assert_eq!(w.live.get(&1),Some(&changed));
        h.replay(&mut w,B,1,Operation::Redo).unwrap();
        assert_eq!(w.live,BTreeMap::from([(1,changed),(3,cart(2.))]));
    }
    #[test]
    fn history_only_removes_created_entities_and_rebinds_on_redo(){
        struct Entities(u128,BTreeMap<u128,Actor>);
        impl World<u8> for Entities {
            fn read(&self,_:Pos)->Option<u8>{Some(0)}
            fn air(&self,v:u8)->bool{v==0}
            fn set(&mut self,_:Pos,_:u8)->bool{panic!()}
            fn spawn(&mut self,a:&Actor)->Option<u128>{self.0+=1;self.1.insert(self.0,a.clone());Some(self.0)}
            fn remove(&mut self,id:u128)->bool{self.1.remove(&id).is_some()}
        }
        let a=Actor{kind:"minecraft:pig".into(),pos:[0.;3],rot:[10.,0.],flags:0,dye:None,pose:None,detail:None};
        let mut w=Entities(8,BTreeMap::from([(8,a.clone())]));
        let mut h=Journal::default();
        let mut task=Task::new(&h,Operation::Place,1,vec![],vec![a]).unwrap();
        assert!(task.step(&mut h,&mut w,B,500).unwrap().is_some());
        w.1.get_mut(&9).unwrap().pos=[11.,2.,7.];
        h.replay(&mut w,B,1,Operation::Undo).unwrap();
        assert_eq!(w.1.len(),1);
        assert!(w.1.contains_key(&8));
        h.replay(&mut w,B,1,Operation::Redo).unwrap();
        assert_eq!(w.1[&10].pos,[0.;3]);
        h.replay(&mut w,B,1,Operation::Undo).unwrap();
        assert_eq!(w.1.len(),1);
    }

    #[derive(Default)]
    struct Cabinets {
        blocks:Map,
        items:u16,
    }
    impl World<u8,u16> for Cabinets {
        fn read(&self,p:Pos)->Option<u8>{self.blocks.read(p)}
        fn air(&self,v:u8)->bool{v==0}
        fn set(&mut self,p:Pos,v:u8)->bool{
            if !self.blocks.set(p,v){return false;}
            if v!=5 && !self.blocks.data.values().any(|&s|s==5){self.items=0;}
            true
        }
        fn load_cargo(&mut self,_:Pos,c:&Cargo)->usize {
            if let Cargo::Items(v)=c{self.items=u16::from(v[0].count);0}else{1}
        }
        fn restore(&mut self,_:Pos,data:&u16)->bool {self.items=*data;true}
        fn metadata(&self,_:Pos,v:u8)->Result<Option<u16>>{Ok((v==5).then_some(self.items))}
    }
    #[test]
    fn undo_protects_new_inventory_and_is_retryable_after_emptying() {
        let mut world=Cabinets::default();
        let mut h=History::<u8,u8,u16>::default();
        let chest=[3,65,5];
        let blocks=[([2,65,5],2),(chest,5)];
        h.place(&mut world,B,1,&blocks,true).unwrap();
        world.items=8;
        assert_eq!(h.replay(&mut world,B,1,Operation::Undo),Err(Failure::Contents(chest)));
        assert_eq!(world.blocks.writes,2);
        world.items=0;
        assert_eq!(h.replay(&mut world,B,1,Operation::Undo).unwrap().count,2);
        assert_eq!(h.replay(&mut world,B,1,Operation::Redo).unwrap().count,2);
        world.items=9;
        assert_eq!(h.replay(&mut world,B,1,Operation::Undo),Err(Failure::Contents(chest)));
    }
    #[test]
    fn inventory_changed_between_ticks_survives_commit_and_rollback() {
        let mut world=Cabinets::default();
        let mut h=History::<u8,u8,u16>::default();
        let chest=[3,65,5];
        let wall=[2,65,5];
        let blocks=[(wall,2),(chest,5)];
        h.place(&mut world,B,1,&blocks,true).unwrap();
        let mut undo=Task::new(&h,Operation::Undo,1,vec![],vec![]).unwrap();
        assert_eq!(undo.step(&mut h,&mut world,B,6),Ok(None));
        world.items=5;
        assert_eq!(undo.step(&mut h,&mut world,B,30),Err(Failure::Reverted(chest)));
        assert_eq!(world.read(chest),Some(5));
        assert_eq!(world.read(wall),Some(2));
        let mut w=Cabinets::default();
        let mut place=Task::new(&h,Operation::Place,1,vec![(chest,5),(wall,2)],vec![]).unwrap();
        assert_eq!(place.step(&mut h,&mut w,B,6),Ok(None));
        w.items=4;
        w.blocks.fail.push(2);
        assert_eq!(place.step(&mut h,&mut w,B,30),Err(Failure::Incomplete(wall)));
        assert_eq!(w.read(chest),Some(5));
    }

    #[test]
    fn overlay_replaces_only_plain_material_and_replays_both_directions(){
        let mut world=Cabinets::default();
        let mut h=History::<u8,u8,u16>::default();
        let chest=[2,64,4];let wall=[3,64,4];
        world.blocks.data.insert(chest,5);world.items=8;
        world.blocks.data.insert(wall,4);
        for op in [Operation::Check,Operation::Place] {
            let mut t=Task::new(&h,op,1,vec![(wall,1),(chest,1)],vec![]).unwrap();
            t.overlay=true;
            while t.step(&mut h,&mut world,B,1).unwrap().is_none(){}
            assert_eq!((t.replaced,t.protected),(1,1));
            if op==Operation::Check{assert_eq!(world.blocks.writes,0);}
        }
        assert_eq!(world.read(wall),Some(1));
        h.replay(&mut world,B,1,Operation::Undo).unwrap();
        assert_eq!(world.read(wall),Some(4));
        h.replay(&mut world,B,1,Operation::Redo).unwrap();
        assert_eq!(world.read(wall),Some(1));
        assert_eq!((world.read(chest),world.items),(Some(5),8));
    }
    #[test]
    fn overlap_can_restore_a_loaded_chest_after_undo_and_busy_rollback(){
        let mut world=Cabinets::default();
        let mut h=History::<u8,u8,u16>::default();
        let chest=[2,64,4];let wall=[3,64,4];
        world.blocks.data.insert(chest,3);
        let mut t=Task::new(&h,Operation::Place,1,vec![(chest,5),(wall,1)],vec![]).unwrap();
        t.overlay=true;
        t.cargo.insert(chest,Cargo::Items(vec![crate::blueprint::Stack{slot:0,id:"minecraft:stone".into(),count:6}]));
        while t.step(&mut h,&mut world,B,3).unwrap().is_none(){}
        assert_eq!((world.items,t.loaded,t.omitted),(6,1,0));
        world.blocks.fail.push(4);
        assert_eq!(h.replay(&mut world,B,1,Operation::Undo),Err(Failure::Reverted(wall)));
        assert_eq!((world.items,world.read(chest)),(6,Some(5)));
        h.replay(&mut world,B,1,Operation::Undo).unwrap();
        assert_eq!((world.read(chest),world.items),(Some(3),0));
        h.replay(&mut world,B,1,Operation::Redo).unwrap();
        assert_eq!((world.read(chest),world.items),(Some(5),6));
    }
}
