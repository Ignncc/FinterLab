//! Small transactional editor for small structures, independent of the game API.
use crate::scene::{Operation, Pos, V};
#[cfg(test)]
use crate::scene::{MATERIALS,Pose};

const LIMIT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Unavailable(Pos), Obstacle(Pos), Overlap(Pos), Distance(Pos),
    Reverted(Pos), Incomplete(Pos), NoHistory, WrongLevel,
}
impl Failure {
    pub fn marker(&self) -> Option<Pos> {
        match *self {
            Self::Unavailable(p)|Self::Obstacle(p)|Self::Overlap(p)|Self::Distance(p)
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

/// The runtime boundary must refuse unknown chunks and out-of-range positions.
pub trait World<S> {
    fn read(&self, pos:Pos) -> Option<S>;
    fn set(&mut self, pos:Pos, state:S) -> bool;
    fn air(&self, state:S) -> bool;
}

#[derive(Clone, Copy)]
pub struct Bounds {
    pub player: [V;2],
    pub border: [f64;4],
}

impl Bounds {
    fn check(self, pos:Pos, solid:bool) -> Result<()> {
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
        if !distance.is_finite() || distance>64.*64. {return Err(Failure::Distance(pos));}
        if solid && (0..3).all(|i| p[i]<b[i] && p[i]+1.>a[i]) {
            return Err(Failure::Overlap(pos));
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Change<S> { pos:Pos, before:S, after:S }

struct Entry<S,L> { level:L, changes:Vec<Change<S>> }

pub struct History<S,L> {
    done: Vec<Entry<S,L>>,
    undone: Vec<Entry<S,L>>,
}
impl<S,L> Default for History<S,L> {
    fn default()->Self {Self{done:Vec::new(),undone:Vec::new()}}
}

impl<S:Copy+Eq,L:Copy+Eq> History<S,L> {
    /// No destination is written until every occupied cell has passed preflight.
    #[cfg(test)]
    pub fn arch(&mut self, world:&mut impl World<S>, bounds:Bounds, level:L,
                pose:Pose, palette:[S;MATERIALS], commit:bool) -> Result<Outcome> {
        let blocks=pose.cells().map(|(pos,index)|(pos,palette[index]));
        self.place(world,bounds,level,&blocks,commit)
    }

    pub fn place(&mut self, world:&mut impl World<S>, bounds:Bounds, level:L,
                 blocks:&[(Pos,S)],commit:bool)->Result<Outcome> {
        let mut changes=Vec::new();
        for &(pos,after) in blocks {
            bounds.check(pos,false)?;
            let before=world.read(pos).ok_or(Failure::Unavailable(pos))?;

            if before==after {continue;}
            if !world.air(before) {return Err(Failure::Obstacle(pos));}
            bounds.check(pos,true)?;
            changes.push(Change{pos,before,after});
        }
        let count=changes.len();
        if commit && count>0 {
            apply(world,&changes)?;
            if self.done.len()==LIMIT {self.done.remove(0);}
            self.done.push(Entry{level,changes});
            self.undone.clear();
        }
        Ok(Outcome{count,skipped:blocks.len()-count})
    }

    /// Each entry stores the inverse of the last successful replay. Replaying
    /// never claims blocks changed by hand or present before the initial paste.
    pub fn replay(&mut self, world:&mut impl World<S>, bounds:Bounds, level:L,
                  op:Operation) -> Result<Outcome> {
        let (src,dst)=match op {
            Operation::Undo=>(&mut self.done,&mut self.undone),
            Operation::Redo=>(&mut self.undone,&mut self.done),
            _=>return Err(Failure::NoHistory),
        };
        let entry=src.last().ok_or(Failure::NoHistory)?;
        if entry.level!=level {return Err(Failure::WrongLevel);}
        let mut changes=Vec::new();
        for &Change{pos,before,after} in &entry.changes {
            bounds.check(pos,false)?;
            let now=world.read(pos).ok_or(Failure::Unavailable(pos))?;
            if now!=after {continue;}
            bounds.check(pos,!world.air(before))?;
            changes.push(Change{pos,before:after,after:before});
        }
        let count=changes.len();
        let skipped=entry.changes.len()-count;
        apply(world,&changes)?;
        src.pop();
        if count>0 {dst.push(Entry{level,changes});}
        Ok(Outcome{count,skipped})
    }
}

fn apply<S:Copy+Eq>(world:&mut impl World<S>, changes:&[Change<S>])->Result<()> {
    for (i,c) in changes.iter().enumerate() {
        // A failed write can have taken effect. Inspect this position too.
        if world.read(c.pos)==Some(c.before) && world.set(c.pos,c.after)
            && world.read(c.pos)==Some(c.after) {continue;}
        let mut ok=true;
        for undo in changes[..=i].iter().rev() {
            match world.read(undo.pos) {
                Some(actual) if actual==undo.before=>{},
                Some(actual) if actual==undo.after=>{
                    world.set(undo.pos,undo.before);
                    ok &= world.read(undo.pos)==Some(undo.before);
                }
                _=>ok=false,
            }
        }
        return Err(if ok {Failure::Reverted(c.pos)} else {Failure::Incomplete(c.pos)});
    }
    Ok(())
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
    const B:Bounds=Bounds{player:[[25.2,-60.,7.1],[25.8,-58.2,7.7]],border:[-300.,-300.,300.,300.]};
    const PAL:[u8;5]=[1,2,3,4,5];
    fn pose()->Pose {Pose::new([26,-60,14],0,false).unwrap()}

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
                  Bounds{player:[[100.;3];2],..B},Bounds{player:[[f64::NAN;3];2],..B}] {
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
            (0..2048).map(|i|(i%2) as u8).collect()).unwrap();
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
}
