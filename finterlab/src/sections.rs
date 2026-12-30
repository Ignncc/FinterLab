//! Source-space surface cache. Geometry stays on the original lattice through
//! translations, quarter turns and mirrors. Only the active guide uses a
//! pre-oriented lattice, since its observations already use those coordinates.
use crate::blueprint::{Blueprint, index, local};
use crate::scene::{basis, Pos, Pose, V};
use crate::survival::{Mark, View};

pub const SIDE:i32=16;
pub(crate) const BUILD_CELLS:usize=65_536;
const SKIP:u8=0xff;
const INTERIOR:u8=0xfe;
const OPAQUE:u8=0x40;
const AXIS:[usize;6]=[1,1,2,2,0,0];

#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Shape { Full, Glass, Other }

#[derive(Clone,Copy)]
pub struct Mapping {
    axes:[usize;3],
    signs:Pos,
    offset:Pos,
}
impl Mapping {
    pub fn new(pose:Pose,pinned:bool)->Self {
        let rows=if pinned {[1,2,3]}else{basis(pose.turn,pose.mirrored)};
        let axes=rows.map(|r|r.unsigned_abs() as usize-1);
        Self{axes,signs:rows.map(|r|i32::from(r.signum())),
            offset:std::array::from_fn(|i|if rows[i]>0 {0}else{pose.span[axes[i]]-1})}
    }
    pub fn point(self,p:Pos)->Pos {
        std::array::from_fn(|i|self.offset[i]+self.signs[i]*p[self.axes[i]])
    }
    pub fn world_span(self,span:Pos)->Pos {self.axes.map(|a|span[a])}
    pub fn source(self,p:Pos)->Pos {
        let mut result=[0;3];
        for a in 0..3 {result[self.axes[a]]=(p[a]-self.offset[a])*self.signs[a];}
        result
    }
    pub fn world_mask(self,mask:u8)->u8 {
        let mut out=0;
        for (face,a) in AXIS.into_iter().enumerate() {
            let from=[4,0,2][self.axes[a]]+((face&1)^usize::from(self.signs[a]<0));
            out|=((mask>>from)&1)<<face;
        }
        out
    }
    pub(crate) fn local_eye(self,eye:V,min:V)->V {
        let mut result=[0.;3];
        for a in 0..3 {
            // A reflected point is span - x, a reflected cell is span - 1 - x.
            result[self.axes[a]]=(eye[a]-min[a]-f64::from(self.offset[a]+i32::from(self.signs[a]<0)))
                *f64::from(self.signs[a]);
        }
        result
    }
}

/// Camera-relative homogeneous half spaces. Horizon's column-major reversed
/// Z projection uses -w <= x,y <= w and 0 <= z <= w. No player angles or
/// nominal FOV are involved. Invalid camera data disables this early reject.
#[derive(Clone,Copy,PartialEq)]
pub struct Frustum([[f64;4];6]);
impl Frustum {
    pub fn new(view:&[f32;16],projection:&[f32;16])->Option<Self>{
        if !view.iter().chain(projection).all(|x|x.is_finite()) {return None;}
        let rows:[[f64;4];4]=std::array::from_fn(|r|std::array::from_fn(|c|
            (0..4).map(|k|f64::from(projection[4*k+r])*f64::from(view[4*c+k])).sum()));
        let side=|i:usize,s:f64|std::array::from_fn(|j|rows[3][j]+s*rows[i][j]);
        let planes=[side(0,1.),side(0,-1.),side(1,1.),side(1,-1.),rows[2],side(2,-1.)];
        planes.iter().all(|p|p[..3].iter().any(|x|x.abs()>1e-14)).then_some(Self(planes))
    }
    pub(crate) fn outside(&self,min:V,max:V)->bool {
        // Keep a guard band for overhanging vanilla parts, camera effects,
        // numerical error and the common depth bias. Horizon does the final
        // exact model-bounds test, including at the edge of the view.
        self.0.iter().any(|p|{
            let mut d=p[3];
            for i in 0..3 {d+=p[i]*if p[i]<0. {min[i]-2.}else{max[i]+2.};}
            d < -1e-6
        })
    }
}

pub struct Geometry<'a> {
    pub clip:&'a Blueprint,
    pub shapes:&'a [Shape],
    pub guide:Option<&'a View>,
    pub hidden:&'a [u64],
    pub faces:bool,
}
const PREVIEW:u8=0;
const GUIDE:u8=1;
const PLACEMENT:u8=2;
const ERRORS:u8=3;
const OUTLINE:u8=4;
impl Geometry<'_> {
    fn shape(&self,id:u16)->Shape {
        self.shapes.get(usize::from(id)-1).copied().unwrap_or(Shape::Full)
    }
    // Both paths use the same lattice, visibility marks and layer cuts.
    // The line pass treats complete glass volumes as enclosing surfaces too.
    #[inline(always)]
    fn face_mask<const MODE:u8>(&self,p:Pos,i:usize,layer:bool)->u8 {
        let id=self.clip.data[i];
        let kind=self.shape(id);
        if matches!(MODE,OUTLINE|ERRORS) && kind==Shape::Other {return 0;}
        let [w,_,d]=self.clip.span;
        let stride=[1,w as usize*d as usize,w as usize];
        let mut mask=0;
        for (face,a) in AXIS.into_iter().enumerate().skip(if layer {2}else{0}) {
            let j=if face%2==0 {
                if p[a]==0 {continue;}
                i-stride[a]
            }else{
                if p[a]+1==self.clip.span[a] {continue;}
                i+stride[a]
            };
            if !self.present::<MODE>(j){continue;}
            let neighbour=self.clip.data[j];
            let other=self.shape(neighbour);
            if other==Shape::Full || (matches!(MODE,OUTLINE|ERRORS) && other==Shape::Glass) ||
                (kind==Shape::Glass && neighbour==id) {mask|=1<<face;}
        }
        mask
    }
    pub fn outline_mask(&self,p:Pos,i:usize,layer:bool,errors:bool)->u8 {
        if errors {self.face_mask::<ERRORS>(p,i,layer)}else{self.face_mask::<OUTLINE>(p,i,layer)}
    }
    pub fn occludes(&self,p:Pos,y:Option<i32>,errors:bool)->bool {
        if y.is_some_and(|row|row!=p[1]) {return false;}
        let i=index(self.clip.span,p);
        let visible=if errors {self.present::<ERRORS>(i)}else{self.present::<OUTLINE>(i)};
        visible && self.shape(self.clip.data[i])!=Shape::Other
    }
    #[cfg(test)]
    pub fn test_mask(&self,p:Pos)->u8 {
        match self.code::<PREVIEW>(p,index(self.clip.span,p),false) {
            INTERIOR=>63,SKIP=>0,code=>code&63,
        }
    }
    // Choose once per section or batch, not seven times per cell. A pinned
    // survival guide and a creative transaction are mutually exclusive.
    fn present<const MODE:u8>(&self,i:usize)->bool {
        self.clip.data[i]!=0 && match MODE {
            PLACEMENT=>self.hidden[i/64]&(1<<(i%64))==0,
            GUIDE|OUTLINE=> !self.guide.is_some_and(|v|matches!(v.marks[i],Mark::Done|Mark::Outside)),
            ERRORS=>self.guide.is_some_and(|v|v.marks[i].conflict()),
            _=>true,
        }
    }
    // Keep the strides and palette references in the section build loop.
    // The additional patch call site otherwise prevents loop hoisting.
    #[inline(always)]
    fn code<const MODE:u8>(&self,p:Pos,i:usize,layer:bool)->u8 {
        if !self.present::<MODE>(i){return SKIP;}
        if !self.faces {return 0;}
        let id=self.clip.data[i];
        let kind=self.shapes[usize::from(id)-1];
        let mask=self.face_mask::<MODE>(p,i,layer);
        // Leave untagged quads of partial models and all guide conflicts
        // available. Never hide a surface against a finished/absent neighbour.
        if kind==Shape::Other || (MODE==GUIDE && self.guide.is_some_and(|v|v.marks[i].conflict())) {return mask;}
        if mask==63 {return INTERIOR;}
        // A nonzero mask already uses Horizon's CPU path. Unmasked models
        // should remain eligible for the engine's fast GPU instance route.
        if kind==Shape::Full && mask!=0 {mask|OPAQUE}else{mask}
    }
}

pub(crate) struct Section {
    low:Pos, span:Pos,
    codes:Vec<u8>,
    visible:Vec<u64>,
    count:usize, interior:usize,
    surfaces:u8,
    ready:bool,
}
impl Section {
    fn volume(&self)->usize {self.span.into_iter().map(|v|v as usize).product()}
    fn words(&self,y:Option<i32>)->impl Iterator<Item=(usize,u64)>+'_ {
        let (lo,hi)=if let Some(y)=y {
            let area=(self.span[0]*self.span[2]) as usize;
            let start=(y-self.low[1]) as usize*area;
            (start,start+area)
        }else{(0,self.volume())};
        (lo/64..hi.div_ceil(64)).map(move |w|{
            let mut bits=self.visible[w];
            if w==lo/64 {bits&=u64::MAX<<(lo%64);}
            if w==hi/64 {bits&=(1u64<<(hi%64))-1;}
            (w,bits)
        })
    }
    pub fn outline_count(&self,y:Option<i32>)->usize {
        if y.is_none(){self.count}else{self.words(y).map(|(_,b)|b.count_ones() as usize).sum()}
    }
    pub fn outline_cells(&self,y:Option<i32>)->impl Iterator<Item=Pos>+'_ {
        self.words(y).flat_map(move |(w,mut bits)|std::iter::from_fn(move ||{
            if bits==0 {return None;}
            let p=local(self.span,w*64+bits.trailing_zeros() as usize);
            bits&=bits-1;
            Some(std::array::from_fn(|i|self.low[i]+p[i]))
        }))
    }
    // Outline membership needs a single bit, with no model culling codes.
    fn set_outline(&mut self,j:usize,present:bool) {
        if self.visible.is_empty() {
            if !present {return;}
            self.visible.resize(self.volume().div_ceil(64),0);
            self.surfaces=0xff;
        }
        let word=&mut self.visible[j/64];
        let bit=1u64<<(j%64);
        if (*word&bit!=0)!=present {
            *word^=bit;
            if present {self.count+=1;}else{self.count-=1;}
        }
    }
    fn set(&mut self,j:usize,code:u8){
        if self.codes.is_empty(){
            let default=if self.interior>0 {INTERIOR}else{SKIP};
            if code==default {return;}
            let n=self.volume();
            self.codes.resize(n,default);
            self.visible.resize(n.div_ceil(64),0);
        }
        let old=std::mem::replace(&mut self.codes[j],code);
        if old==code {return;}
        self.interior=self.interior-usize::from(old==INTERIOR)+usize::from(code==INTERIOR);
        self.count=self.count-usize::from(old<INTERIOR)+usize::from(code<INTERIOR);
        if (old<INTERIOR)!=(code<INTERIOR) {self.visible[j/64]^=1<<(j%64);}
        // This union may become conservative after an edit, never narrower.
        if code<INTERIOR {self.surfaces|=if code&OPAQUE==0 {0xff}else{!code&63};}
    }
    fn build<const MODE:u8>(&mut self,geo:&Geometry,layer:bool){
        let mut j=0;
        for y in self.low[1]..self.low[1]+self.span[1] {
            for z in self.low[2]..self.low[2]+self.span[2] {
                let first=index(geo.clip.span,[self.low[0],y,z]);
                for x in 0..self.span[0] {
                    if MODE==ERRORS || MODE==OUTLINE {
                        self.set_outline(j,geo.present::<MODE>(first+x as usize));
                        j+=1;
                        continue;
                    }
                    let p=[self.low[0]+x,y,z];
                    let code=geo.code::<MODE>(p,first+x as usize,layer);
                    // A uniform prefix needs no allocation. On the first
                    // exception, set() materializes the rest with that default.
                    if j==0 && code==INTERIOR {
                        self.interior=self.volume();
                    }
                    self.set(j,code);
                    j+=1;
                }
            }
        }
        self.ready=true;
    }
    fn bounds(&self,map:Mapping,delta:V)->(V,V) {
        let a=map.point(self.low);
        let b=map.point(std::array::from_fn(|i|self.low[i]+self.span[i]-1));
        (std::array::from_fn(|i|delta[i]+f64::from(a[i].min(b[i]))),
         std::array::from_fn(|i|delta[i]+f64::from(a[i].max(b[i])+1)))
    }
}

#[derive(Default,Debug,Clone,Copy,PartialEq,Eq)]
pub struct Stats {
    pub submitted:usize, pub interior:usize, pub outside:usize, pub back:usize,
    pub sampled:usize, pub built:usize, pub culled:usize, pub pending:usize,
}
#[derive(Clone,Copy,PartialEq)]
pub struct Camera {
    pub eye:V, pub min:V, pub frustum:Option<Frustum>, pub solid:bool,
}
pub struct Grid {
    layer:Option<i32>, step:Pos, dims:Pos,
    outline_filter:Option<bool>,
    sections:Vec<Section>, queue:Vec<(usize,usize,u8)>,
    // Exact number of non-air source cells already classified, only for
    // immutable, unpinned previews. Placement validates the entire clip.
    classified:usize,
}
impl Grid {
    #[cfg(test)]
    pub fn storage_bytes(&self)->usize {
        self.sections.capacity()*size_of::<Section>()+self.queue.capacity()*size_of::<(usize,usize,u8)>()
            +self.sections.iter().map(|s|s.codes.capacity()+8*s.visible.capacity()).sum::<usize>()
    }
    pub fn new(span:Pos,layer:Option<i32>,side:i32)->Self {
        let mut size=span;
        if layer.is_some(){size[1]=1;}
        let mut step=size.map(|v|v.min(side));
        // Thin strips would otherwise allocate millions of tiny section headers.
        // Coalesce along their longest axis without growing a regular 16³ tile.
        let longest=(0..3).max_by_key(|&i|size[i]).unwrap_or(0);
        let area=step[(longest+1)%3]*step[(longest+2)%3];
        step[longest]=step[longest].max((256/area).min(size[longest]));
        let dims=std::array::from_fn(|i|1+(size[i]-1)/step[i]);
        let n=dims.into_iter().map(|v|v as usize).product::<usize>();
        let sections=(0..n).map(|j|{
            let q=local(dims,j);
            let mut low=std::array::from_fn(|i|q[i]*step[i]);
            let span=std::array::from_fn(|i|step[i].min(size[i]-low[i]));
            if let Some(y)=layer {low[1]=y;}
            Section{low,span,codes:vec![],visible:vec![],count:0,interior:0,surfaces:0,ready:false}
        }).collect();
        Self{layer,step,dims,sections,queue:vec![],classified:0,outline_filter:None}
    }
    pub fn outlines(span:Pos,errors_only:bool)->Self {
        Self{outline_filter:Some(errors_only),..Self::new(span,None,SIDE)}
    }
    pub fn layer(&self)->Option<i32>{self.layer}
    pub fn outline_tile(&self,p:Pos)->usize {
        index(self.dims,std::array::from_fn(|a|p[a]/self.step[a]))
    }
    pub fn patch(&mut self,geo:&Geometry,changed:&[Pos]){
        if self.outline_filter==Some(true) {self.patch_cells::<ERRORS>(geo,changed);}
        else if self.outline_filter==Some(false) {self.patch_cells::<OUTLINE>(geo,changed);}
        else if geo.hidden.is_empty(){self.patch_cells::<GUIDE>(geo,changed);}
        else{self.patch_cells::<PLACEMENT>(geo,changed);}
    }
    fn patch_cells<const MODE:u8>(&mut self,geo:&Geometry,changed:&[Pos]){
        for &p in changed {
            if self.layer.is_some_and(|y|y!=p[1]) {continue;}
            for face in 0..=6 {
                let mut q=p;
                if face<6 {
                    if !geo.faces || (face<2 && self.layer.is_some()){continue;}
                    let a=AXIS[face];
                    q[a]+=if face%2==0 {-1}else{1};
                    if !(0..geo.clip.span[a]).contains(&q[a]){continue;}
                    // All retirements are applied before the patch. Interior
                    // neighbours in this batch clear themselves exactly once.
                    if MODE==PLACEMENT && !geo.present::<PLACEMENT>(index(geo.clip.span,q)){continue;}
                }
                let mut tile=std::array::from_fn(|i|q[i]/self.step[i]);
                if self.layer.is_some(){tile[1]=0;}
                let s=&mut self.sections[index(self.dims,tile)];
                if !s.ready {continue;}
                let j=index(s.span,std::array::from_fn(|i|q[i]-s.low[i]));
                let i=index(geo.clip.span,q);
                if MODE==ERRORS || MODE==OUTLINE {s.set_outline(j,geo.present::<MODE>(i));}
                else {s.set(j,geo.code::<MODE>(q,i,self.layer.is_some()));}
            }
        }
    }
    pub fn visit(&mut self,geo:&Geometry,map:Mapping,camera:Camera,capacity:usize,
                 mut emit:impl FnMut(Pos,usize,u8))->Stats {
        self.visit_visible(geo,map,camera,capacity,None,|p,i,m|{emit(p,i,m);true})
    }
    // Both renderers use the same frustum, deferred build budget and near-first
    // preparation. Only the model renderer spends one instance per visited cell.
    fn prepare_visible(&mut self,geo:&Geometry,map:Mapping,camera:Camera,capacity:usize,y:Option<i32>)->Stats {
        let mut stats=Stats::default();
        let delta=crate::scene::minus(camera.min,camera.eye);
        let eye=map.local_eye(camera.eye,camera.min);
        self.queue.clear();
        let mut work=0;
        let mut candidates=0;
        let mut deferred=false;
        let immutable=geo.guide.is_none() && geo.hidden.is_empty() && self.layer.is_none();
        for (j,s) in self.sections.iter().enumerate(){
            if y.is_some_and(|y|y<s.low[1] || y>=s.low[1]+s.span[1]) {continue;}
            if s.ready && s.count==0 {stats.interior+=s.interior;continue;}
            let (min,max)=s.bounds(map,delta);
            stats.interior+=s.interior;
            if camera.frustum.is_some_and(|f|f.outside(min,max)) {
                stats.culled+=1;
                stats.outside+=s.count;
                deferred|=!s.ready;
                continue;
            }
            let away=if camera.solid {away_faces(s.low,s.span,eye)}else{0};
            if s.ready && s.surfaces & !away==0 {stats.back+=s.count;continue;}
            let dist=(0..3).map(|i|{let d=min[i].max(-max[i]).max(0.);d*d}).sum::<f64>();
            self.queue.push((dist as usize,j,away));
            candidates+=if s.ready {s.count}else{s.volume()};
        }
        if candidates>capacity.min(BUILD_CELLS) {self.queue.sort_unstable();}
        let mut ready=0;
        for i in 0..self.queue.len() {
            let (dist,j,away)=self.queue[i];
            let s=&mut self.sections[j];
            if !s.ready {
                if work>=BUILD_CELLS {stats.pending+=1;continue;}
                if self.outline_filter==Some(true) {s.build::<ERRORS>(geo,false);}
                else if self.outline_filter==Some(false) {s.build::<OUTLINE>(geo,false);}
                else if immutable {s.build::<PREVIEW>(geo,false);}
                else if geo.hidden.is_empty(){s.build::<GUIDE>(geo,self.layer.is_some());}
                else{s.build::<PLACEMENT>(geo,false);}
                if immutable {self.classified+=s.count+s.interior;}
                work+=s.volume();
                stats.built+=1;
                stats.interior+=s.interior;
                if s.count==0 {continue;}
                if s.surfaces & !away==0 {stats.back+=s.count;continue;}
            }
            self.queue[ready]=(dist,j,away);
            ready+=1;
        }
        self.queue.truncate(ready);
        if immutable && deferred && stats.pending==0 {
            stats.outside+=geo.clip.count-self.classified;
        }
        stats
    }
    pub fn outline_sections(&mut self,geo:&Geometry,map:Mapping,camera:Camera,y:Option<i32>)
        ->(Stats,impl Iterator<Item=(usize,&Section)>+Clone) {
        let stats=self.prepare_visible(geo,map,camera,BUILD_CELLS,y);
        (stats,self.queue.iter().map(|&(_,j,_)|(j,&self.sections[j])))
    }
    pub fn visit_visible(&mut self,geo:&Geometry,map:Mapping,camera:Camera,capacity:usize,
                 y:Option<i32>,mut emit:impl FnMut(Pos,usize,u8)->bool)->Stats {
        let mut stats=self.prepare_visible(geo,map,camera,capacity,y);
        let eye=map.local_eye(camera.eye,camera.min);
        let mut full=false;
        for &(_,j,away) in &self.queue {
            let s=&self.sections[j];
            if full || stats.submitted==capacity {stats.sampled+=s.outline_count(y);continue;}
            let straddles=camera.solid && away.count_ones()<3;
            let mut seen=0;
            'words: for (w,mut bits) in s.words(y) {
                while bits!=0 {
                    let k=w*64+bits.trailing_zeros() as usize;
                    bits&=bits-1;
                    seen+=1;
                    let code=if self.outline_filter.is_some(){0}else{s.codes[k]};
                    let mut mask=code&63;
                    if code&OPAQUE!=0 {mask|=away;}
                    if mask==63 && code&OPAQUE!=0 {stats.back+=1;continue;}
                    let rel=local(s.span,k);
                    let p=std::array::from_fn(|a|s.low[a]+rel[a]);
                    // If a section straddles the eye, opposite boundary faces
                    // can point away even when no section-wide test applies.
                    if straddles && code&OPAQUE!=0 {
                        for (a,face) in [4,0,2].into_iter().enumerate() {
                            let d=eye[a]-f64::from(p[a]);
                            if d>0.5 {mask|=1<<face;}
                            if d<0.5 {mask|=1<<(face+1);}
                        }
                        if mask==63 {stats.back+=1;continue;}
                    }
                    full=!emit(map.point(p),index(geo.clip.span,p),mask);
                    if full {stats.sampled+=1;}else{stats.submitted+=1;}
                    if full || stats.submitted==capacity {
                        stats.sampled+=s.outline_count(y)-seen;
                        break 'words;
                    }
                }
            }
        }
        stats
    }
}

// Only reject directions facing away for every cell of the entire box.
// Keep both sides near a plane, including when the camera enters the model.
fn away_faces(low:Pos,span:Pos,eye:V)->u8 {
    let mut away=0;
    for (a,face) in [4,0,2].into_iter().enumerate(){
        if eye[a]<f64::from(low[a])-0.5 {away|=1<<(face+1);}
        if eye[a]>f64::from(low[a]+span[a])+0.5 {away|=1<<face;}
    }
    away
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survival::Guide;
    use std::sync::Arc;

    fn camera()->Camera {Camera{eye:[8.,8.,30.],min:[0.;3],frustum:None,solid:false}}
    fn pose(span:Pos)->Pose {Pose::new([0;3],0,false).unwrap().with_span(span)}
    fn stone(span:Pos)->Blueprint {
        Blueprint::new(span,vec!["minecraft:stone".into()],vec![1;crate::blueprint::volume(span).unwrap()]).unwrap()
    }
    fn project(yaw:f32,fov:f32)->Frustum {
        let (s,c)=yaw.to_radians().sin_cos();
        let f=1./(fov.to_radians()*0.5).tan();
        Frustum::new(&[c,0.,s,0., 0.,1.,0.,0., -s,0.,c,0., 0.,0.,0.,1.],
                     &[f,0.,0.,0., 0.,f,0.,0., 0.,0.,0.0001,-1., 0.,0.,0.05,0.]).unwrap()
    }
    #[test]
    fn perspective_switch_and_fast_pan_use_extracted_eye_and_projection(){
        let clip=stone([16;3]);
        let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&[],faces:true};
        let mut grid=Grid::new(clip.span,None,SIDE);
        let map=Mapping::new(pose(clip.span),false);
        for (n,(z,yaw,visible)) in [(30.,0.,true),(34.,0.,true),(-10.,180.,true),
            (-10.,0.,false),(30.,180.,false),(30.,0.,true)].into_iter().cycle().take(120).enumerate(){
            let cam=Camera{eye:[8.,8.,z],frustum:Some(project(yaw,70.)),solid:true,..camera()};
            let stats=grid.visit(&geo,map,cam,16384,|p,_,mask|{
                assert_eq!(p[2],if z>0. {15}else{0});
                assert_eq!(mask,if z>0. {55}else{59});
            });
            assert_eq!(stats.submitted,if visible {256}else{0});
            assert_eq!(stats.built,usize::from(n==0));
            assert_eq!(stats.submitted+stats.back+stats.interior+stats.outside,4096);
        }
        assert!(project(0.,30.).outside([14.,0.,-20.],[15.,1.,-19.]));
        assert!(!project(0.,105.).outside([14.,0.,-20.],[15.,1.,-19.]));
        assert!(!project(0.,70.).outside([-2.;3],[2.;3]));
        assert!(Frustum::new(&[0.;16],&[f32::NAN;16]).is_none());
    }
    #[test]
    fn deferred_sections_cost_no_mesh_and_visible_work_starts_near_the_camera(){
        let clip=stone([16,16,512]);
        let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&[],faces:true};
        let map=Mapping::new(pose(clip.span),false);
        let mut grid=Grid::new(clip.span,None,SIDE);
        let mut cam=Camera{eye:[8.,8.,530.],solid:true,frustum:Some(project(180.,70.)),..camera()};
        let empty=grid.storage_bytes();
        let behind=grid.visit(&geo,map,cam,16384,|_,_,_|panic!());
        assert_eq!((behind.pending,behind.built,behind.outside),(0,0,clip.count));
        assert_eq!(grid.storage_bytes(),empty);
        cam.frustum=Some(project(0.,70.));
        let first=grid.visit(&geo,map,cam,16384,|p,_,_|assert_eq!(p[2],511));
        assert!(first.pending>0);
        assert_eq!(first.submitted,256);
        let next=grid.visit(&geo,map,cam,16384,|_,_,_|{});
        assert_eq!(next.pending,0);
        assert_eq!(next.submitted+next.interior+next.outside+next.back,clip.count);
        cam.frustum=None;
        let all=grid.visit(&geo,map,cam,16384,|_,_,_|{});
        assert_eq!(all.pending+all.outside,0);
        assert_eq!(all.submitted+all.interior+all.back,clip.count);
    }
    #[test]
    fn all_48_transforms_preserve_cells_and_cull_directions_without_rebuild(){
        let clip=stone([19,5,3]);
        let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&[],faces:true};
        let mut grid=Grid::new(clip.span,None,SIDE);
        for mirrored in [false,true] {for turn in 0..24 {
            let p=Pose{turn,mirrored,..pose(clip.span)};
            let map=Mapping::new(p,false);
            let size=p.output_size();
            let cam=Camera{min:[20_000_000.,3.,-29_000_000.],..camera()};
            let stats=grid.visit(&geo,map,cam,16384,|at,i,mask|{
                assert_eq!(at,p.remap(local(clip.span,i)));
                let world=map.world_mask(mask);
                for (face,a) in AXIS.into_iter().enumerate(){
                    assert_eq!(world&(1<<face)==0,at[a]==if face%2==0 {0}else{size[a]-1});
                }
            });
            assert_eq!(stats.interior,17*3);
            if mirrored || turn!=0 {assert_eq!(stats.built,0);}
        }}
    }
    #[test]
    fn retirements_affect_deferred_tiles_and_neighbours_across_compressed_interiors(){
        let clip=stone([48;3]);
        let mut grid=Grid::new(clip.span,None,SIDE);
        let map=Mapping::new(pose(clip.span),false);
        let mut cam=Camera{eye:[24.,24.,90.],solid:true,frustum:Some(project(180.,70.)),..camera()};
        let mut hidden=vec![0u64;clip.data.len().div_ceil(64)];
        let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&hidden,faces:true};
        let off=grid.visit(&geo,map,cam,16384,|_,_,_|panic!());
        assert_eq!((off.built,off.culled),(0,27));
        let first=[24,24,47];
        let i=index(clip.span,first);
        hidden[i/64]|=1<<(i%64);
        let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&hidden,faces:true};
        grid.patch(&geo,&[first]);
        cam.frustum=Some(project(0.,70.));
        for _ in 0..2 {
            grid.visit(&geo,map,cam,16384,|p,_,_|assert_ne!(p,first));
        }
        let changed:Vec<_>=(32..47).map(|z|[24,24,z]).collect();
        for &p in &changed {
            let i=index(clip.span,p);
            hidden[i/64]|=1<<(i%64);
        }
        let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&hidden,faces:true};
        grid.patch(&geo,&changed);
        let mut seen=false;
        let stats=grid.visit(&geo,map,cam,16384,|p,_,mask|{
            if p[0]==24 && p[1]==24 {assert_eq!((p[2],mask),(31,55));seen=true;}
        });
        assert!(seen);
        assert_eq!((stats.built,stats.pending,stats.sampled),(0,0,0));
        assert_eq!(stats.submitted+stats.interior+stats.back+stats.outside,clip.count-16);
    }

    #[test]
    fn guide_changes_patch_both_sides_of_boundary_and_layer_restores_caps(){
        let clip=Arc::new(stone([32,3,3]));
        let mut guide=Guide::new(clip.clone(),[0;3],(0,256)).unwrap();
        let mut full=Grid::new(clip.span,None,SIDE);
        let mut slice=Grid::new(clip.span,Some(1),SIDE);
        let map=Mapping::new(pose(clip.span),true);
        for mark in [Mark::Missing,Mark::Done,Mark::Wrong,Mark::Missing] {
            guide.scan(|p,_|if p==[16,1,1]{mark}else{Mark::Missing});
            guide.scan(|p,_|if p==[16,1,1]{mark}else{Mark::Missing});
            let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:Some(&guide.view),hidden:&[],faces:true};
            for g in [&mut full,&mut slice] {
                g.patch(&geo,&[[16,1,1]]);
                let layer=g.layer().is_some();
                let mut edge=false;
                let mut center=false;
                g.visit(&geo,map,camera(),16384,|p,_,mask|{
                    if layer {assert_eq!(p[1],1);assert_eq!(mask&3,0);}
                    if p==[16,1,1]{center=true;}
                    if p==[15,1,1]{edge=mask&32==0;}
                });
                assert_eq!(edge,mark==Mark::Done);
                assert_eq!(center,mark==Mark::Wrong || (mark!=Mark::Done && layer));
            }
        }
    }
    #[test]
    fn compressed_interior_reopens_across_section_corners_and_matches_a_fresh_build(){
        let clip=Arc::new(stone([48;3]));
        let mut guide=Guide::new(clip.clone(),[0;3],(0,256)).unwrap();
        let mut grid=Grid::new(clip.span,None,SIDE);
        let map=Mapping::new(pose(clip.span),true);
        let at=[16;3];
        for mark in [Mark::Unknown,Mark::Done,Mark::Wrong,Mark::Missing] {
            Arc::make_mut(&mut guide.view.marks)[index(clip.span,at)]=mark;
            let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:Some(&guide.view),hidden:&[],faces:true};
            grid.patch(&geo,&[at]);
            let collect=|g:&mut Grid|{
                let mut cells=vec![];
                loop {
                    cells.clear();
                    let stats=g.visit(&geo,map,camera(),usize::MAX,|p,_,m|cells.push((p,m)));
                    if stats.pending==0 {return (cells,stats.interior);}
                    assert_ne!(stats.built,0);
                }
            };
            let result=collect(&mut grid);
            assert_eq!(result,collect(&mut Grid::new(clip.span,None,SIDE)));
            let center=&grid.sections[index(grid.dims,[1;3])];
            if mark==Mark::Unknown {
                assert_eq!(center.codes.capacity()+center.visible.capacity(),0);
                assert!(grid.storage_bytes()>0);
            }
            if mark==Mark::Done {
                assert_eq!(result.1,46usize.pow(3)-7);
                assert_eq!(center.count,3);
            }
        }
    }
    #[test]
    fn only_identical_glass_and_opaque_neighbours_cover_a_face(){
        let clip=Blueprint::new([6,1,1],["stone","glass","red_stained_glass","oak_slab"]
            .map(|n|format!("minecraft:{n}")).to_vec(),vec![1,2,2,3,4,1]).unwrap();
        for faces in [true,false] {
            let geo=Geometry{clip:&clip,shapes:&[Shape::Full,Shape::Glass,Shape::Glass,Shape::Other],guide:None,hidden:&[],faces};
            let mut grid=Grid::new(clip.span,None,SIDE);
            let mut masks=vec![];
            grid.visit(&geo,Mapping::new(pose(clip.span),false),camera(),16384,|_,_,m|masks.push(m));
            assert_eq!(masks,if faces {[0,48,16,0,32,0]}else{[0;6]});
        }
    }
    #[test]
    fn large_plan_progresses_then_reuses_surfaces_without_an_instance_limit_of_its_own(){
        let clip=stone([100,40,100]);
        let geo=Geometry{clip:&clip,shapes:&[Shape::Full],guide:None,hidden:&[],faces:true};
        for _ in 0..3 {
            let mut grid=Grid::new(clip.span,None,SIDE);
            let map=Mapping::new(pose(clip.span),false);
            let mut stats=grid.visit(&geo,map,camera(),8192,|_,_,_|{});
            assert!(stats.pending>0);
            for _ in 0..10 {
                if stats.pending==0 {break;}
                stats=grid.visit(&geo,map,camera(),8192,|_,_,_|{});
            }
            assert_eq!(stats.pending,0);
            assert_eq!(stats.submitted,8192);
            assert_eq!(stats.interior+stats.submitted+stats.sampled,clip.count);
            let again=grid.visit(&geo,map,camera(),usize::MAX,|_,_,_|{});
            assert_eq!(again.built,0);
            assert_eq!(again.submitted,clip.count-98*38*98);
            assert_eq!(again.sampled,0);
        }
    }
}
