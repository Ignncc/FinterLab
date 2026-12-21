//! Local, transient geometry. No game objects, writes, files or network calls.
pub type V = [f64; 3];
pub const AXES: [&str; 3] = ["X", "Y", "Z"];
pub const TIP: f64 = 2.65;
pub const COUNT: usize = 15;
pub const MODES: [(&str, Mode); 6] = [
    ("ghost", Mode::Ghost), ("solid", Mode::Solid), ("box", Mode::Box),
    ("faces", Mode::Faces), ("gizmo", Mode::Gizmo), ("all", Mode::All),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Ghost, Solid, Box, Faces, Gizmo, All }
impl Mode {
    pub fn models(self) -> bool { matches!(self, Self::Ghost | Self::Solid | Self::All) }
    pub fn edges(self) -> bool { matches!(self, Self::Box | Self::Gizmo | Self::All) }
    pub fn faces(self) -> bool { matches!(self, Self::Faces | Self::All) }
    pub fn axes(self) -> bool { matches!(self, Self::Gizmo | Self::All) }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ghost => "Fantasma", Self::Solid => "Opaco", Self::Box => "Bordes",
            Self::Faces => "Caras", Self::Gizmo => "Ejes", Self::All => "Conjunto",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action { Show(Mode), Here, Clear, Status, Help }

pub fn parse(command: &str) -> Option<Action> {
    let mut words = command.split_whitespace();
    if words.next()? != "flab" { return None; }
    let arg = words.next().unwrap_or("help");
    if words.next().is_some() { return Some(Action::Help); }
    Some(match arg {
        "clear" => Action::Clear, "here" => Action::Here, "status" => Action::Status,
        _ => MODES.iter().find(|(name,_)| *name == arg)
            .map_or(Action::Help, |&(_, mode)| Action::Show(mode)),
    })
}

pub fn shift(mut p: V, axis: usize, distance: f64) -> V {
    p[axis] += distance;
    p
}
fn minus(a: V, b: V) -> V { std::array::from_fn(|i| a[i] - b[i]) }
fn dot(a: V, b: V) -> f64 { a[0]*b[0]+a[1]*b[1]+a[2]*b[2] }

#[derive(Debug, Clone, Copy)]
pub struct Ray { pub eye: V, pub dir: V }
impl Ray {
    pub fn new(eye: V, forward: V) -> Option<Self> {
        let length = dot(forward,forward).sqrt();
        if !length.is_finite() || length < 1e-7 || !eye.iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(Self { eye, dir:forward.map(|v| v/length) })
    }

    // Column-major right-handed view. Inverse rotation of camera-space -Z.
    pub fn from_view(eye: V, view: &[f32;16]) -> Option<Self> {
        Self::new(eye, [-f64::from(view[2]),-f64::from(view[6]),-f64::from(view[10])])
    }

    // Closest point on an infinite axis to the centre ray. Reject unstable
    // end-on views and rays whose closest point is behind the viewer.
    fn projected(&self, pivot: V, axis: usize) -> Option<f64> {
        let w = minus(pivot,self.eye);
        let cosine = self.dir[axis];
        let denom = 1.0 - cosine*cosine;
        if denom < 0.015 { return None; }
        let t = (dot(self.dir,w) - w[axis]*cosine) / denom;
        (t > 0.1).then_some(t*cosine - w[axis])
    }

    pub fn pick(&self, pivot: V) -> Option<Hit> {
        let mut best = None;
        let mut least = f64::INFINITY;
        for axis in 0..3 {
            let Some(s) = self.projected(pivot,axis) else { continue };
            if s < 0.25 || s > TIP+0.15 { continue; }
            let point = shift(pivot,axis,s.min(TIP));
            let delta = minus(point,self.eye);
            let depth = dot(delta,self.dir);
            if depth <= 0.25 { continue; }
            let miss = (dot(delta,delta)-depth*depth).max(0.0).sqrt();
            let tolerance = (depth*0.016).clamp(0.08,0.23) + if s>TIP-0.45 {0.09} else {0.0};
            if miss <= tolerance && miss < least {
                best = Some(Hit { axis, along:s });
                least = miss;
            }
        }
        best
    }
}

#[derive(Clone,Copy,Debug)]
pub struct Hit { pub axis: usize, along: f64 }
#[derive(Clone,Copy,Debug)]
pub struct Drag { hit: Hit, pivot: V }
#[derive(Clone,Copy,Debug)]
pub struct Scene {
    pub min: V, pub wide_x: bool, pub hover: Option<Hit>, drag: Option<Drag>,
}

impl Scene {
    // Face the largest horizontal view component and keep the base above a
    // flat floor even if the player points at the ground.
    pub fn in_front(ray: Ray) -> Self {
        let [x,y,z]=ray.dir;
        let len=x.hypot(z);
        let (x,z)=if len<1e-5 {(0.0,1.0)} else {(x/len,z/len)};
        let wide_x=z.abs()>=x.abs();
        let mid_x=(ray.eye[0]+x*8.0).floor();
        let mid_z=(ray.eye[2]+z*8.0).floor();
        let base=ray.eye[1].floor()-1.0+(y.max(0.0)*6.0).round();
        let min=[mid_x-if wide_x {2.0} else {1.0},base,mid_z-if wide_x {1.0} else {2.0}];
        Self{ min, wide_x, hover:None, drag:None }
    }

    pub fn size(&self) -> V { if self.wide_x {[5.,4.,3.]} else {[3.,4.,5.]} }
    pub fn pivot(&self) -> V {
        let extent=self.size();
        std::array::from_fn(|i| self.min[i]+extent[i]*0.5)
    }

    pub fn axis(&self) -> Option<usize> {
        self.drag.map(|d|d.hit.axis).or(self.hover.map(|h|h.axis))
    }
    pub fn dragging(&self) -> bool { self.drag.is_some() }
    pub fn press(&mut self) -> bool {
        let Some(hit) = self.hover else {return false};
        self.drag=Some(Drag{hit,pivot:self.pivot()});
        true
    }
    pub fn release(&mut self) -> bool {
        self.hover=None;
        self.drag.take().is_some()
    }
    pub fn track(&mut self, ray: Ray) {
        if let Some(Drag{hit,pivot})=self.drag {
            if let Some(s)=ray.projected(pivot,hit.axis) {
                let delta=(s-hit.along).round();
                // Don't jump across a singularity when looking along an axis.
                if delta.abs()<=32.0 {
                    self.min[hit.axis]=pivot[hit.axis]-0.5*self.size()[hit.axis]+delta;
                }
            }
        } else {
            self.hover=ray.pick(self.pivot());
        }
    }

    pub fn corner(&self, mask: usize) -> V {
        let size=self.size();
        std::array::from_fn(|i| self.min[i]+if mask&(1<<i)!=0 {size[i]} else {0.0})
    }

    pub fn position(&self, [x,y,z]: [i32;3]) -> V {
        let v=if self.wide_x {[x,y,z]} else {[z,y,x]};
        std::array::from_fn(|i| self.min[i]+f64::from(v[i]))
    }

    pub fn blocks(&self) -> [(V,usize,u8);COUNT] {
        let cells = ARCH.map(|(p,material)| (self.position(p),material));
        cells.map(|(p,material)| {
            // Skip internal faces. Direction order is down/up/north/south/west/east.
            let mut hidden=0u8;
            for (face,axis) in [1,1,2,2,0,0].into_iter().enumerate() {
                let adjacent=shift(p,axis,if face%2==0 {-1.0} else {1.0});
                if cells.iter().any(|(q,_)| *q==adjacent) {hidden|=1<<face;}
            }
            (p,material,hidden)
        })
    }
}

// A freestanding 5 x 4 x 3 arch. Plain model references only, no bundled textures.
const ARCH: [([i32;3],usize);COUNT] = [
    ([0,0,0],0), ([0,0,1],0), ([0,0,2],0),
    ([4,0,0],0), ([4,0,1],0), ([4,0,2],0),
    ([0,1,1],0), ([0,2,1],0), ([4,1,1],0), ([4,2,1],0),
    ([0,3,1],1), ([1,3,1],1), ([2,3,1],2), ([3,3,1],1), ([4,3,1],1),
];

#[cfg(test)]
mod tests {
    use super::*;
    fn ray(from:V,to:V)->Ray{Ray::new(from,minus(to,from)).unwrap()}

    #[test]
    fn parser_owns_only_the_lab_prefix() {
        for cmd in ["flabx", "flabby ghost", "/set stone", "wand", ""] {
            assert_eq!(parse(cmd),None);
        }
        for (name,mode) in MODES {
            assert_eq!(parse(&format!("flab {name}")),Some(Action::Show(mode)));
        }
        assert_eq!(parse("flab   clear  "),Some(Action::Clear));
        assert_eq!(parse("flab clear ghost"),Some(Action::Help));
        assert_eq!(parse("flab here"),Some(Action::Here));
        assert_eq!(parse("flab"),Some(Action::Help));
    }

    #[test]
    fn mode_isolation() {
        assert!(Mode::Ghost.models() && !Mode::Ghost.faces() && !Mode::Ghost.axes());
        assert!(!Mode::Box.faces() && !Mode::Box.models() && Mode::Box.edges());
        assert!(!Mode::Faces.edges() && !Mode::Faces.models() && Mode::Faces.faces());
        assert!(!Mode::Gizmo.models() && Mode::Gizmo.axes() && Mode::Gizmo.edges());
        assert!(Mode::All.models() && Mode::All.axes() && Mode::All.faces() && Mode::All.edges());
    }

    #[test]
    fn camera_conventions_and_invalid_input() {
        let mut m=[0.;16];
        m[10]=1.;
        assert_eq!(Ray::from_view([0.;3],&m).unwrap().dir,[0.,0.,-1.]);
        m[2]=-1.;
        m[10]=0.;
        assert_eq!(Ray::from_view([0.;3],&m).unwrap().dir,[1.,0.,0.]);
        assert!(Ray::new([0.;3],[0.;3]).is_none());
        assert!(Ray::new([f64::NAN;3],[1.;3]).is_none());
    }

    #[test]
    fn all_cardinal_views_have_integral_bounds_and_unique_blocks() {
        for dir in [[0.,0.,1.],[0.,0.,-1.],[1.,0.,0.],[-1.,0.,0.]] {
            let s=Scene::in_front(Ray::new([-11.6,-58.4,9.2],dir).unwrap());
            assert_eq!(s.min[1],-60.);
            assert!(s.min.iter().all(|n|n.fract()==0.));
            let mut count=[0usize;3];
            let cells=s.blocks();
            let mut hidden_faces=0;
            for (i,&(p,k,mask)) in cells.iter().enumerate() {
                assert!(cells[..i].iter().all(|q|q.0!=p));
                for a in 0..3 {
                    assert!(p[a]>=s.min[a] && p[a]<s.corner(7)[a]);
                }
                count[k]+=1;
                hidden_faces+=mask.count_ones();
                for (face,a) in [1,1,2,2,0,0].into_iter().enumerate() {
                    let pos=shift(p,a,if face%2==0 {-1.} else {1.});
                    let partner=cells.iter().find(|q|q.0==pos);
                    assert_eq!(partner.is_some(),mask&(1<<face)!=0);
                    if let Some(other)=partner {assert_ne!(other.2&(1<<(face^1)),0);}
                }
            }
            assert_eq!(hidden_faces,28);
            assert_eq!(count,[10,4,1]);
        }
    }

    #[test]
    fn drag_is_axis_locked_snapped_reversible_and_not_cumulative() {
        for axis in 0..3 {
            let mut s=Scene::in_front(Ray::new([25.,70.,-80.],[0.,0.,1.]).unwrap());
            let start=s.min;
            let p=s.pivot();
            let eye=shift(p,(axis+1)%3,10.);
            s.track(ray(eye,shift(p,axis,2.)));
            assert_eq!(s.axis(),Some(axis));
            assert!(s.press());
            for delta in [0.1,0.7,3.,3.,-2.,0.] {
                s.track(ray(eye,shift(p,axis,2.+delta)));
                assert_eq!(s.min,shift(start,axis,delta.round()));
            }
            assert!(s.release());
            s.track(ray(eye,shift(p,axis,5.)));
            assert_eq!(s.min,start);
        }
    }

    #[test]
    fn no_hits_behind_camera_at_pivot_or_on_parallel_axis() {
        let r=Ray::new([0.,0.,0.],[0.,0.,1.]).unwrap();
        assert!(r.pick([0.,0.,9.]).is_none());
        assert!(r.pick([-2.,0.,-9.]).is_none());
        assert!(r.projected([0.,0.,5.],2).is_none());
        assert!(r.pick([-4.,0.,9.]).is_none());
    }
}
