//! Clip a merged edge against full cells without needing a depth texture.
//! Every ray from an axis-parallel edge to the eye has the same projection
//! in the other two axes. Traverse that projection once, subtracting the
//! perspective shadow of each occupied cell from the visible intervals.
use super::{Geometry,Mapping,Run,Lane};

fn subtract(spans:&mut Vec<(i64,i64)>,a:i64,b:i64) {
    let mut i=0;
    while i<spans.len() {
        let (lo,hi)=spans[i];
        if a>=hi || b<=lo {i+=1;continue;}
        if a<=lo && b>=hi {spans.swap_remove(i);continue;}
        if a>lo {
            spans[i].1=a;
            if b<hi {spans.push((b,hi));}
        }else {spans[i].0=b;}
        i+=1;
    }
}

pub(super) fn clip(geo:&Geometry,map:Mapping,eye:[f64;3],run:Run,layer:Option<i32>,errors:bool,
                   spans:&mut Vec<(i64,i64)>,budget:&mut usize)->bool {
    let Lane{axis:a,u,v}=run.lane;
    let span=map.world_span(geo.clip.span);
    let (b,c)=((a+1)%3,(a+2)%3);
    let mut cell=[0;3];
    let mut next=[f64::INFINITY;3];
    let mut step=[0.;3];
    let mut dir=[0;3];
    for (k,x) in [(b,u),(c,v)] {
        let x=x as f64/256.;
        let d=eye[k]-x;
        // An outward ray on the envelope leaves the volume immediately.
        if (x<=0. && d<=0.) || (x>=f64::from(span[k]) && d>=0.) {return true;}
        cell[k]=x.floor() as i32;
        if d.abs()<1e-12 {continue;}
        if d<0. && x.fract()==0. {cell[k]-=1;}
        dir[k]=if d>0. {1}else{-1};
        next[k]=(f64::from(cell[k]+i32::from(d>0.))-x)/d;
        step[k]=1./d.abs();
    }
    let mut t=0.;
    let (lo,hi)=(run.lo as f64/256.,run.hi as f64/256.);
    let e=eye[a];
    while t<1. && !spans.is_empty() {
        if *budget==0 {return false;}
        *budget-=1;
        let end=next[b].min(next[c]).min(1.);
        let bound=|x:f64,s:f64|x+(e-x)*s;
        let first=(bound(lo,t).min(bound(lo,end)).floor() as i32).max(0);
        let last=(bound(hi,t).max(bound(hi,end)).ceil() as i32).min(span[a]);
        for x in first..last {
            if *budget==0 {return false;}
            *budget-=1;
            cell[a]=x;
            if !geo.occludes(map.source(cell),layer,errors){continue;}
            // Project the near and far ends of the voxel back to the edge.
            let project=|x:i32,s:f64|e+(f64::from(x)-e)/(1.-s).max(1e-12);
            let left=project(x,t).min(project(x,end));
            let right=project(x+1,t).max(project(x+1,end));
            let l=(left*256.).round() as i64;
            let r=(right*256.).round() as i64;
            if r>l {
                if spans.len()>*budget {return false;}
                *budget-=spans.len();
                subtract(spans,l,r);
            }
            if spans.is_empty(){return true;}
        }
        for k in [b,c] {
            if next[k]<=end+1e-12 {
                cell[k]+=dir[k];
                if !(0..span[k]).contains(&cell[k]) {return true;}
                next[k]+=step[k];
            }
        }
        t=end;
    }
    true
}
