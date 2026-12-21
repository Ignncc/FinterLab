//! Picking and drawing use the same polygon. A side-on ring still accepts a
//! single click; the drag captures its axis and cannot jump to a crossing ring.
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;
use crate::scene::{dot,minus,Pose,Ray,V};

pub const SEGMENTS:usize=64;
pub const RADIUS:f64=3.18;
const STEP:f64=TAU/SEGMENTS as f64;

pub fn point(pivot:V,axis:usize,angle:f64,radius:f64)->V {
    let (sin,cos)=angle.sin_cos();
    let mut p=pivot;
    p[(axis+2)%3]+=cos*radius;
    p[(axis+1)%3]+=sin*radius;
    p
}

pub fn vertex(pivot:V,axis:usize,k:usize)->V {
    static CIRCLE:OnceLock<[(f64,f64);SEGMENTS]>=OnceLock::new();
    let (sin,cos)=CIRCLE.get_or_init(||std::array::from_fn(|i|(i as f64*STEP).sin_cos()))[k%SEGMENTS];
    let mut p=pivot;
    p[(axis+2)%3]+=cos*RADIUS;
    p[(axis+1)%3]+=sin*RADIUS;
    p
}

fn wrapped(angle:f64)->f64 { (angle+PI).rem_euclid(TAU)-PI }

#[derive(Debug,Clone,Copy)]
pub struct RingHit { pub axis:usize, pub angle:f64, dir:V }

pub fn pick(ray:Ray,pivot:V,only:Option<usize>)->Option<RingHit> {
    closest(ray,pivot,only,None)
}

fn closest(ray:Ray,pivot:V,only:Option<usize>,previous:Option<f64>)->Option<RingHit> {
    let mut best=None;
    let mut score=f64::INFINITY;
    for axis in 0..3 {
        if only.is_some_and(|a|a!=axis) {continue;}
        let mut end=vertex(pivot,axis,0);
        for k in 0..SEGMENTS {
            let start=end;
            end=vertex(pivot,axis,k+1);
            let v=minus(end,start);
            let p=minus(start,ray.eye);
            // Project the segment into a plane perpendicular to the view ray.
            let along=dot(v,ray.dir);
            let denom=dot(v,v)-along*along;
            if denom<1e-12 {continue;}
            let t=((dot(p,ray.dir)*along-dot(p,v))/denom).clamp(0.,1.);
            let delta=std::array::from_fn(|i|p[i]+t*v[i]);
            let depth=dot(delta,ray.dir);
            if depth<=0.1 {continue;}
            let miss=(dot(delta,delta)-depth*depth).max(0.).sqrt();
            let tolerance=if previous.is_some() {0.72} else {(depth*0.014).clamp(0.08,0.23)};
            if miss>tolerance {continue;}
            let angle=(k as f64+t)*STEP;
            let bias=previous.map_or(depth*0.00002,|last|wrapped(angle-last).abs()*0.003);
            let error=miss/depth+bias;
            if error<score {
                score=error;
                best=Some(RingHit{axis,angle,dir:ray.dir});
            }
        }
    }
    best
}

#[derive(Debug,Clone,Copy)]
pub struct Spin {
    pub hit:RingHit,
    pub base:Pose,
    pub pivot:V,
    pub moved:bool,
    pub steps:i32,
    pub angle:f64,
}

impl Spin {
    pub fn new(hit:RingHit,base:Pose,pivot:V)->Self {
        Self{hit,base,pivot,moved:false,steps:0,angle:hit.angle}
    }

    pub fn track(&mut self,ray:Ray)->Option<Pose> {
        let axis=self.hit.axis;
        let dir=ray.dir[axis];
        if dot(self.hit.dir,ray.dir)<0.99955 {self.moved=true;}
        // A ray nearly parallel to the plane would intersect very far away.
        // In that view follow the closest visible arc instead.
        let angle=if dir.abs()>0.06 && (self.pivot[axis]-ray.eye[axis]).abs()>0.15 {
            let t=(self.pivot[axis]-ray.eye[axis])/dir;
            if t<=0.1 {return None;}
            let at=|i:usize|ray.eye[i]+t*ray.dir[i]-self.pivot[i];
            let u=at((axis+2)%3);
            let v=at((axis+1)%3);
            if !(0.45..=RADIUS*3.).contains(&u.hypot(v)) {return None;}
            v.atan2(u)
        } else {
            closest(ray,self.pivot,Some(axis),Some(self.angle))?.angle
        };
        self.angle=angle;
        if wrapped(angle-self.hit.angle).abs()>0.09 {self.moved=true;}
        if !self.moved {return None;}
        // Four degrees of hysteresis either side of the 45° boundary.
        let error=wrapped(angle-self.hit.angle-f64::from(self.steps)*FRAC_PI_2);
        if error.abs() < 49.0_f64.to_radians() {return None;}
        self.steps+=(error/FRAC_PI_2).round() as i32;
        Some(self.base.rotated(axis,self.steps.rem_euclid(4) as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Scene,shift};
    fn fixture()->Scene {
        Scene::in_front(Ray::new([25.,-58.4,7.],[0.,0.,1.]).unwrap())
    }
    fn aim(p:V,axis:usize,degrees:f64,side:f64)->Ray {
        let eye=shift(p,axis,side);
        Ray::new(eye,minus(point(p,axis,degrees.to_radians(),RADIUS),eye)).unwrap()
    }

    #[test]
    fn closed_rotation_rings_can_be_picked_from_either_side() {
        let pivot=fixture().pivot();
        for a in 0..3 {
            assert_eq!(vertex(pivot,a,0),vertex(pivot,a,SEGMENTS));
            for side in [-9.,9.] {
                let ray=aim(pivot,a,32.,side);
                assert_eq!(pick(ray,pivot,None).unwrap().axis,a);
                assert!(pick(ray,pivot,Some((a+1)%3)).is_none());
                assert!(pick(Ray::new(ray.eye,ray.dir.map(|n|-n)).unwrap(),pivot,None).is_none());
            }
        }
    }

    #[test]
    fn clicks_turn_once_but_focus_loss_does_not_turn() {
        for a in 0..3 {
            let mut s=fixture();
            let original=s.pose().unwrap();
            s.track_rings(aim(s.pivot(),a,26.,8.),None);
            assert!(s.press());
            assert!(s.release());
            assert_eq!(s.pose(),Some(original));
            for q in 1..=4 {
                let ray=aim(s.pivot(),a,26.,8.);
                s.track_rings(ray,Some(a));
                assert!(s.press());
                for _ in 0..4 {s.track_rings(ray,Some(a));}
                assert!(s.finish());
                assert!(!s.finish());
                assert_eq!(s.pose(),Some(original.rotated(a,q)));
            }
        }
    }

    #[test]
    fn dragging_locks_axis_crosses_zero_and_snaps_at_each_quarter() {
        for a in 0..3 {for sign in [-1.,1.] {
            let mut s=fixture();
            let base=s.pose().unwrap();
            let pivot=s.pivot();
            s.track_rings(aim(pivot,a,325.,9.),None);
            assert!(s.press());
            for degrees in (0..=360).step_by(5) {
                let signed=f64::from(degrees)*sign;
                s.track_rings(aim(pivot,a,325.+signed,9.),None);
                assert_eq!(s.axis(),Some(a));
                if degrees%90==0 {
                    let q=((signed/90.) as i32).rem_euclid(4) as u8;
                    assert_eq!(s.pose(),Some(base.rotated(a,q)));
                }
            }
            s.finish();
            assert_eq!(s.pose(),Some(base));
        }}
    }

    #[test]
    fn near_boundary_jitter_and_centre_crossing_do_not_flip_the_preview() {
        let mut s=fixture();
        let p=s.pivot();
        let base=s.pose().unwrap();
        s.track_rings(aim(p,1,0.,9.),Some(1));
        assert!(s.press());
        for (degrees,q) in [(44.,0),(46.,0),(51.,1),(45.,1),(43.,1),(39.,0)] {
            s.track_rings(aim(p,1,degrees,9.),None);
            assert_eq!(s.pose(),Some(base.rotated(1,q)));
        }
        s.track_rings(Ray::new(shift(p,1,9.),[0.,-1.,0.]).unwrap(),None);
        s.finish();
        assert_eq!(s.pose(),Some(base));
    }

    #[test]
    fn edge_on_ring_can_be_clicked_without_an_unstable_plane_intersection() {
        let mut s=fixture();
        let p=s.pivot();
        let base=s.pose().unwrap();
        let eye=shift(p,2,-9.);
        let ray=Ray::new(eye,minus(shift(p,0,RADIUS),eye)).unwrap();
        s.track_rings(ray,Some(1));
        assert!(s.press());
        s.track_rings(ray,Some(1));
        assert!(s.finish());
        assert_eq!(s.pose(),Some(base.rotated(1,1)));
    }
}
