//! F8 scenes have independent depth passes. Split on a plane between cells and
//! submit the far subtree first, using the same camera and clip for every leaf.
use crate::{blueprint::{self,Blueprint},scene::Pos,special};
use mod_api::{BlockState,DrawContext,Scene,SceneBlock,SceneView,SCENE_MAX_BLOCKS,SCENE_MAX_TEXTURED_QUADS};
use std::collections::HashMap;

const BUDGET:usize=4*SCENE_MAX_BLOCKS;
#[derive(Clone,Copy,Debug)]
struct Cell { pos:Pos, id:u16, faces:usize }
impl Cell {
    fn cost(self)->usize {self.faces.max(1)}
}
struct Batch { scene:Scene, extras:special::Chests }
enum Node<T> {
    Leaf(T),
    Split { axis:usize, lo:Box<Node<T>>, hi:Box<Node<T>> },
}
impl<T> Node<T> {
    fn visit(&self,near_high:[bool;3],f:&mut impl FnMut(&T)) {
        match self {
            Self::Leaf(batch)=>f(batch),
            Self::Split{axis,lo,hi}=>{
                let (far,near)=if near_high[*axis]{(lo,hi)}else{(hi,lo)};
                far.visit(near_high,f);
                near.visit(near_high,f);
            }
        }
    }
}
fn partition<T>(cells:&mut [Cell],leaf:&impl Fn(&[Cell])->T)->Node<T> {
    let blocks=cells.iter().filter(|c|c.faces==0).count();
    let faces=cells.iter().map(|c|c.faces).sum::<usize>();
    if blocks<=SCENE_MAX_BLOCKS && faces<=SCENE_MAX_TEXTURED_QUADS {
        return Node::Leaf(leaf(cells));
    }
    // Choose a plane close to the median. Prefer horizontal cuts for buildings.
    let mid=cells.len()/2;
    let mut best=(usize::MAX,1,0);
    for axis in [1,2,0] {
        cells.sort_unstable_by_key(|c|c.pos[axis]);
        let pivot=cells[mid].pos[axis];
        for i in [cells.partition_point(|c|c.pos[axis]<pivot),cells.partition_point(|c|c.pos[axis]<=pivot)] {
            if i>0 && i<cells.len() && mid.abs_diff(i)<best.0 {best=(mid.abs_diff(i),axis,i);}
        }
        if best.0<=cells.len()/8 {break;}
    }
    let (_,axis,i)=best;
    // Cells are unique and a single miniature always fits a leaf.
    if i==0 {return Node::Leaf(leaf(cells));}
    cells.sort_unstable_by_key(|c|c.pos[axis]);
    let (lo,hi)=cells.split_at_mut(i);
    Node::Split{axis,lo:Box::new(partition(lo,leaf)),hi:Box::new(partition(hi,leaf))}
}

// For dense plans, remove a cell only if all six neighbours fully hide it.
// Partial geometry, glass and unknown states never close the surrounding volume.
fn enclosed(clip:&Blueprint,solid:&[bool],p:Pos,i:usize)->bool {
    let [w,_,d]=clip.span;
    let strides=[1,w as usize*d as usize,w as usize];
    (0..3).all(|a|p[a]>0 && p[a]+1<clip.span[a] &&
        [i-strides[a],i+strides[a]].into_iter().all(|j|solid[clip.data[j] as usize]))
}

// Large previews use contiguous spatial bins. Keep one representative of every
// occupied bin, preferring the upper surface. Never stride through the file.
fn collect(clip:&Blueprint,solid:&[bool],cost:&[usize])->(Vec<Cell>,i32) {
    let mut cells=Vec::<Cell>::new();
    let mut bins=HashMap::<Pos,usize>::new();
    let mut work=0usize;
    let mut scale=1;
    let mut push=|pos:Pos,id:u16|{
        let entry=Cell{pos,id,faces:cost[id as usize]};
        if scale>1 {
            let key=pos.map(|n|n/scale);
            if let Some(&i)=bins.get(&key) {
                let old:Cell=cells[i];
                // The last solid block in X,Z,Y order is the topmost one.
                if id==0 || (old.id!=0 && old.pos[1]>pos[1]) {return;}
                work-=old.cost();
                cells[i]=entry;
            }else{
                bins.insert(key,cells.len());
                cells.push(entry);
            }
        }else{cells.push(entry);}
        work+=entry.cost();
        while work>BUDGET {
            scale*=2;
            bins.clear();
            work=0;
            let mut n=0;
            for i in 0..cells.len() {
                let c=cells[i];
                let key=c.pos.map(|v|v/scale);
                if let Some(&j)=bins.get(&key) {
                    let old=cells[j];
                    if c.id!=0 && (old.id==0 || c.pos[1]>=old.pos[1]) {
                        work=work-old.cost()+c.cost();
                        cells[j]=c;
                    }
                }else{
                    bins.insert(key,n);
                    cells[n]=c;
                    work+=c.cost();
                    n+=1;
                }
            }
            cells.truncate(n);
        }
    };
    let trim=clip.count>BUDGET;
    for (i,&id) in clip.data.iter().enumerate() {
        if id==0 {continue;}
        let p=blueprint::local(clip.span,i);
        if trim && enclosed(clip,solid,p,i){continue;}
        push(p,id);
    }
    for &i in clip.unresolved.keys(){push(blueprint::local(clip.span,i),0);}
    if scale>1 {for c in &mut cells {c.pos=c.pos.map(|v|v/scale);}}
    (cells,scale)
}

#[derive(Default)]
pub struct Thumbnail {
    tree:Option<Node<Batch>>,
    pub span:Pos,
    pub reduced:bool,
}
impl Thumbnail {
    pub fn new(clip:&Blueprint,palette:&[BlockState],solid:&[bool])->Self {
        let mut cost=vec![6]; // diagnostic marker
        let mut probe=Vec::new();
        for name in &clip.palette {
            probe.clear();
            special::miniature(&mut probe,[0;3],name);
            cost.push(probe.len());
        }
        let (mut cells,scale)=collect(clip,solid,&cost);
        let tree=partition(&mut cells,&|slice|{
            let mut blocks=Vec::with_capacity(slice.len());
            let mut extras=special::Chests::default();
            for &Cell{pos,id,faces} in slice {
                if id==0 {
                    special::mini_box(&mut extras.faces,pos,[0.25,0.25,0.25,0.75,0.75,0.75],0xffff5cdd);
                }else if faces>0 {
                    special::miniature(&mut extras.faces,pos,&clip.palette[id as usize-1]);
                }else{
                    blocks.push(SceneBlock::new(pos,palette[id as usize-1],None));
                }
            }
            Batch{scene:Scene::new(blocks),extras}
        });
        Self{tree:Some(tree),span:clip.span.map(|n|1+(n-1)/scale),reduced:scale>1}
    }
    pub fn draw(&self,d:&mut dyn DrawContext,bounds:[f32;4],view:SceneView)->bool {
        let Some(tree)=&self.tree else{return false};
        let (s,c)=view.yaw.to_radians().sin_cos();
        let mut success=true;
        tree.visit([s>=0.,view.pitch>=0.,c<=0.],&mut |batch|{
            if !batch.extras.draw(d,bounds,&batch.scene,view) {
                // Retain ordinary blocks if a sprite failed, but report missing extras.
                let result=d.draw_scene(bounds,&batch.scene,view);
                if !batch.extras.faces.is_empty() ||
                    !matches!(result,Ok(())|Err(mod_api::SceneError::TooManyScenes)) {success=false;}
            }
        });
        success
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn full_houses_keep_each_cell_once_and_fit_every_pass() {
        for n in [3537,10475] {
            let span=[47,39,35];
            let mut data=vec![0;47*39*35];
            // Scatter 128 chests and the remaining ordinary blocks throughout the grid.
            for i in 0..n {data[i*6]=if i<128 {2}else{1};}
            let plan=Blueprint::new(span,vec!["minecraft:spruce_slab".into(),"minecraft:chest".into()],data).unwrap();
            let mut probe=Vec::new();
            special::miniature(&mut probe,[0;3],&plan.palette[1]);
            assert!(!probe.is_empty());
            let (mut cells,scale)=collect(&plan,&[false;3],&[6,0,probe.len()]);
            assert_eq!((cells.len(),scale),(n,1));
            let batches=partition(&mut cells,&|v|v.to_vec());
            for side in [[true;3],[false;3],[true,false,false],[false,true,true]] {
                let mut seen=HashSet::new();
                batches.visit(side,&mut |v|{
                    assert!(v.iter().filter(|c|c.faces==0).count()<=SCENE_MAX_BLOCKS);
                    assert!(v.iter().map(|c|c.faces).sum::<usize>()<=SCENE_MAX_TEXTURED_QUADS);
                    for c in v {
                        assert!(seen.insert(c.pos));
                        assert_eq!(plan.data[blueprint::index(span,c.pos)],c.id);
                    }
                });
                assert_eq!(seen.len(),n);
            }
        }
    }

    #[test]
    fn long_rows_and_quad_only_batches_reverse_order_with_camera() {
        for (n,faces) in [(5000,0),(600,15)] {
            let mut cells=(0..n).map(|x|Cell{pos:[x,0,0],id:1,faces}).collect::<Vec<_>>();
            let batches=partition(&mut cells,&|v|{
                assert!(v.len()<=SCENE_MAX_BLOCKS && v.len()*faces<=SCENE_MAX_TEXTURED_QUADS);
                v[0].pos[0]
            });
            let mut front=Vec::new();
            let mut back=Vec::new();
            batches.visit([true;3],&mut |&x|front.push(x));
            batches.visit([false;3],&mut |&x|back.push(x));
            assert!(front.len()>1 && front.windows(2).all(|w|w[0]<w[1]));
            front.reverse();
            assert_eq!(front,back);
        }
    }

    #[test]
    fn submit_all_chest_faces_at_all_eight_angles() {
        use mod_api::{SceneTexturedQuad,SceneWithQuadsError};
        struct Recorder { views:Vec<SceneView>, first:Vec<f32>, faces:usize }
        impl DrawContext for Recorder {
            fn draw_scene_with_quads(&mut self,_:[f32;4],scene:&Scene,view:SceneView,faces:&[SceneTexturedQuad])
                ->Result<(),SceneWithQuadsError> {
                assert!(scene.blocks.is_empty());
                assert!(!faces.is_empty() && faces.len()<=SCENE_MAX_TEXTURED_QUADS);
                self.views.push(view);
                self.first.push(faces[0].corners[0][0]);
                self.faces+=faces.len();
                Ok(())
            }
        }
        // Chest geometry uses textured quads only. No registry handles are needed.
        let plan=Blueprint::new([600,1,1],vec!["minecraft:chest".into()],vec![1;600]).unwrap();
        let sample=Thumbnail::new(&plan,&[],&[false;2]);
        assert!(!sample.reduced);
        for angle in 0..8 {
            let view=SceneView::new([300.,0.5,0.5],35.+45.*angle as f32,28.,1.);
            let mut d=Recorder{views:Vec::new(),first:Vec::new(),faces:0};
            assert!(sample.draw(&mut d,[0.,0.,600.,200.],view));
            assert_eq!(d.faces,600*15);
            assert!(d.views.len()>1 && d.views.iter().all(|v|*v==view));
            assert!(d.first.windows(2).all(|x|if angle<4 {x[0]<x[1]}else{x[0]>x[1]}));
        }
    }

    #[test]
    fn dense_preview_keeps_an_unbroken_shell_and_preserves_the_source() {
        let plan=Blueprint::new([100,30,100],vec!["minecraft:stone".into()],vec![1;300000]).unwrap();
        let (cells,scale)=collect(&plan,&[false,true],&[6,0]);
        assert_eq!(scale,2);
        let occupied=cells.iter().map(|c|c.pos).collect::<HashSet<_>>();
        for x in 0..50 {for y in 0..15 {for z in 0..50 {
            let boundary=x==0 || x==49 || z==0 || z==49 || y==0 || y==14;
            assert_eq!(occupied.contains(&[x,y,z]),boundary);
        }}}
        assert_eq!(plan.count,300000);
        assert!(plan.data.iter().all(|&id|id==1));
    }

    #[test]
    fn partial_neighbours_and_unknown_positions_stay_visible() {
        let mut plan=Blueprint::new([3;3],vec!["minecraft:stone".into(),"minecraft:glass".into()],vec![
            1,1,1,1,2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,0]).unwrap();
        assert!(!enclosed(&plan,&[false,true,false],[1;3],13));
        plan.unresolved.insert(26,"custom:future_block".into());
        let (cells,scale)=collect(&plan,&[false,true,false],&[6,0,0]);
        assert_eq!((cells.len(),scale),(27,1));
        assert!(cells.iter().any(|c|c.pos==[2;3] && c.id==0 && c.faces==6));
    }
}
