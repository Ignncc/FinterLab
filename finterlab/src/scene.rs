//! Local, transient geometry. No game objects, writes, files or network calls.
use crate::gizmo::{self, RingHit, Spin};

pub type V = [f64; 3];
pub const AXES: [&str; 3] = ["X", "Y", "Z"];
pub const TIP: f64 = 2.65;
pub const COUNT: usize = 15;
pub const MODES: [(&str, Mode); 10] = [
    ("ghost", Mode::Ghost), ("solid", Mode::Solid), ("box", Mode::Box),
    ("faces", Mode::Faces), ("gizmo", Mode::Gizmo), ("all", Mode::All),
    ("rings", Mode::Rings(None)), ("rings x", Mode::Rings(Some(0))),
    ("rings y", Mode::Rings(Some(1))), ("rings z", Mode::Rings(Some(2))),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Ghost, Solid, Box, Faces, Gizmo, All, Selection, Rings(Option<usize>) }
impl Mode {
    pub fn models(self) -> bool { matches!(self, Self::Ghost | Self::Solid | Self::All | Self::Rings(_)) }
    pub fn edges(self) -> bool { matches!(self, Self::Box | Self::Selection | Self::Gizmo | Self::All | Self::Rings(_)) }
    pub fn faces(self) -> bool { matches!(self, Self::Faces | Self::All) }
    pub fn axes(self) -> bool { matches!(self, Self::Gizmo | Self::All | Self::Rings(_)) }
    pub fn label(self,lang:crate::lang::Language) -> &'static str {
        match self {
            Self::Ghost => lang.text("Fantasma","Ghost"), Self::Solid => lang.text("Opaco","Solid"),
            Self::Box => lang.text("Bordes","Edges"), Self::Faces => lang.text("Caras","Faces"),
            Self::Gizmo => lang.text("Ejes","Axes"), Self::All => lang.text("Conjunto","All"),
            Self::Rings(_) => lang.text("Anillos","Rings"), Self::Selection => lang.text("Selección","Selection"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation { Check, Place, Undo, Redo }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Show(Mode), Overlay(bool), Here, Clear, Status, Help, Rotate(u8), Turn(usize,u8), Flip(usize),
    Move(usize, i32), Request(Operation), Library(Tool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Corner(usize), Copy, Paste, Demo, Slots, Save(u8,bool), Load(u8), Import(u8,bool),
}
pub const FILE_COMMANDS:[&str;5]=["save","overwrite","load","import schem","import litematic"];

pub const CONTROLS: &[(&str, Action)] = &[
    ("pos1",Action::Library(Tool::Corner(0))), ("pos2",Action::Library(Tool::Corner(1))),
    ("copy",Action::Library(Tool::Copy)), ("paste",Action::Library(Tool::Paste)),
    ("demo",Action::Library(Tool::Demo)), ("slots",Action::Library(Tool::Slots)),
    ("clear", Action::Clear), ("here", Action::Here), ("status", Action::Status),
    ("help", Action::Help), ("rotate", Action::Rotate(1)), ("rotate 90", Action::Rotate(1)),
    ("rotate 180", Action::Rotate(2)), ("rotate 270", Action::Rotate(3)),
    ("rotate x 90", Action::Turn(0,1)), ("rotate x 180", Action::Turn(0,2)), ("rotate x 270", Action::Turn(0,3)),
    ("rotate y 90", Action::Turn(1,1)), ("rotate y 180", Action::Turn(1,2)), ("rotate y 270", Action::Turn(1,3)),
    ("rotate z 90", Action::Turn(2,1)), ("rotate z 180", Action::Turn(2,2)), ("rotate z 270", Action::Turn(2,3)),
    ("rings off", Action::Show(Mode::All)),
    ("flip x", Action::Flip(0)), ("flip z", Action::Flip(2)),
    ("move east", Action::Move(0, 1)), ("move west", Action::Move(0, -1)),
    ("move up", Action::Move(1, 1)), ("move down", Action::Move(1, -1)),
    ("move south", Action::Move(2, 1)), ("move north", Action::Move(2, -1)),
    ("overlay on",Action::Overlay(true)), ("overlay off",Action::Overlay(false)),
    ("check", Action::Request(Operation::Check)), ("place", Action::Request(Operation::Place)),
    ("undo", Action::Request(Operation::Undo)), ("redo", Action::Request(Operation::Redo)),
];

pub fn parse(command: &str) -> Option<Action> {
    let mut words = command.split_whitespace();
    if words.next()? != "flab" { return None; }
    let args = words.collect::<Vec<_>>().join(" ");
    if let Some((name,id))=args.rsplit_once(' ') {
        if id.len()==1 && matches!(id.as_bytes()[0],b'1'..=b'9') {
            let n=id.as_bytes()[0]-b'0';
            return Some(match name {
                "save"=>Action::Library(Tool::Save(n,false)),
                "overwrite"=>Action::Library(Tool::Save(n,true)),
                "load"=>Action::Library(Tool::Load(n)),
                "import schem"=>Action::Library(Tool::Import(n,false)),
                "import litematic"=>Action::Library(Tool::Import(n,true)),
                _=>Action::Help,
            });
        }
    }
    Some(CONTROLS.iter().find(|(name,_)| *name == args).map(|&(_,action)| action)
        .or_else(|| MODES.iter().find(|(name,_)| *name == args).map(|&(_,m)| Action::Show(m)))
        .unwrap_or(Action::Help))
}

pub type Pos = [i32; 3];
pub const GOLD: usize = 3;
pub const LOG: usize = 4;
pub const MATERIALS: usize = 5;

// Each row selects one signed local coordinate for a world coordinate.
// A tilt chooses where local +Y points, then there are four rolls about
// that local axis. Codes 0..3 retain the original upright yaw convention.
pub(crate) const EXTENTS: Pos = [5,4,3];
const TILT: [(usize,u8);6] = [(0,0),(0,2),(0,1),(0,3),(2,1),(2,3)];
const TILT_LABEL: [&str;6] = ["","X180°","X90°","X270°","Z90°","Z270°"];

fn rotate_rows(mut rows:[i8;3], axis:usize, steps:u8)->[i8;3] {
    let u=(axis+2)%3;
    let v=(axis+1)%3;
    for _ in 0..steps%4 {
        (rows[u],rows[v])=(-rows[v],rows[u]);
    }
    rows
}

pub(crate) fn basis(code:u8, mirrored:bool)->[i8;3] {
    let local=[if mirrored {-1} else {1},2,3];
    let (axis,steps)=TILT[(code/4) as usize];
    rotate_rows(rotate_rows(local,1,code%4),axis,steps)
}

#[cfg(test)]
fn extent(turn:u8)->V { size_for(turn,EXTENTS) }

fn size_for(turn:u8,span:Pos)->V {
    basis(turn,false).map(|r|f64::from(span[r.unsigned_abs() as usize-1]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pose {
    pub min: Pos,
    pub turn: u8,
    pub mirrored: bool,
    pub span: Pos,
}

impl Pose {
    pub fn new([x,y,z]: Pos, turn: i32, mirrored: bool) -> Option<Self> {
        if !(0..24).contains(&turn) || !(-30_000_000..30_000_000).contains(&x)
            || !(-30_000_000..30_000_000).contains(&z)
            || !(-20_000_000..20_000_000).contains(&y) { return None; }
        Some(Self { min:[x,y,z], turn:turn as u8, mirrored, span:EXTENTS })
    }

    pub fn with_span(mut self,span:Pos)->Self {self.span=span;self}

    pub fn output_size(self)->Pos {size_for(self.turn,self.span).map(|n|n as i32)}

    pub fn remap(self,local:Pos)->Pos {
        let rows=basis(self.turn,self.mirrored);
        std::array::from_fn(|i|{
            let j=rows[i].unsigned_abs() as usize-1;
            self.min[i]+if rows[i]>0 {local[j]} else {self.span[j]-1-local[j]}
        })
    }

    pub fn source_cell(self,world:Pos)->Option<Pos> {
        let mut local=[0;3];
        for (a,row) in basis(self.turn,self.mirrored).into_iter().enumerate() {
            let j=row.unsigned_abs() as usize-1;
            let d=world[a].checked_sub(self.min[a])?;
            if !(0..self.span[j]).contains(&d){return None;}
            local[j]=if row>0 {d}else{self.span[j]-1-d};
        }
        Some(local)
    }

    pub fn mapped_axis(self,axis:usize)->usize {
        let rows=basis(self.turn,false);
        rows.iter().position(|r|r.unsigned_abs() as usize==axis+1).unwrap_or(axis)
    }

    pub fn log_axis(self)->usize {
        let rows=basis(self.turn,false);
        if rows[0].abs()==1 {0} else if rows[1].abs()==1 {1} else {2}
    }

    pub fn cells(self) -> [(Pos, usize); COUNT] {
        ARCH.map(|(p,k)|(self.remap(p),k))
    }

    pub fn names(self) -> [&'static str; MATERIALS] {
        let logs=["minecraft:oak_log[axis=x]","minecraft:oak_log[axis=y]","minecraft:oak_log[axis=z]"];
        ["minecraft:stone_bricks","minecraft:oak_planks","minecraft:diamond_block",
         "minecraft:gold_block",logs[self.log_axis()]]
    }

    pub fn rotated(self, axis:usize, steps:u8)->Self {
        self.reorient(rotate_rows(basis(self.turn,self.mirrored),axis,steps),self.mirrored)
    }

    fn flipped(self, axis:usize)->Self {
        let mut rows=basis(self.turn,self.mirrored);
        rows[axis]=-rows[axis];
        self.reorient(rows,!self.mirrored)
    }

    fn reorient(self, rows:[i8;3], mirrored:bool)->Self {
        let Some(turn)=(0..24).find(|&n|basis(n,mirrored)==rows) else {return self;};
        // Odd and even widths cannot always share an exact centre on the grid.
        // Pick the same centre cell on every turn to prevent accumulated drift.
        let old=size_for(self.turn,self.span);
        let new=size_for(turn,self.span);
        let min=std::array::from_fn(|i|self.min[i]+(old[i] as i32)/2-(new[i] as i32)/2);
        Self::new(min,turn.into(),mirrored).map(|p|p.with_span(self.span)).unwrap_or(self)
    }
}

pub fn shift(mut p: V, axis: usize, distance: f64) -> V {
    p[axis] += distance;
    p
}
pub(crate) fn minus(a: V, b: V) -> V { std::array::from_fn(|i| a[i] - b[i]) }
pub(crate) fn dot(a: V, b: V) -> f64 { a[0]*b[0]+a[1]*b[1]+a[2]*b[2] }

#[derive(Debug, Clone, Copy)]
pub struct Ray { pub eye: V, pub dir: V }
impl Ray {
    // Express only the picking ray in units of the drawn handles. Distances
    // used to translate the actual selection remain in world blocks.
    pub fn handle_space(self,pivot:V,scale:f64)->Self {
        Self{eye:minus(self.eye,pivot).map(|x|x/scale),dir:self.dir}
    }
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
            let tolerance = if s>TIP-0.45 {0.22} else {0.13};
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
    pub min: V, turn: u8, mirrored: bool, span:Pos, hover: Option<Hit>, drag: Option<Drag>,
    ring_hover:Option<RingHit>, pub spin:Option<Spin>,
    pub handle_scale:f64,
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
        let turn=if wide_x { if z>=0. {0} else {2} } else if x<0. {1} else {3};
        Self{ min, turn, mirrored:false, span:EXTENTS, hover:None, drag:None, ring_hover:None, spin:None,handle_scale:1. }
    }

    fn from_box(min:Pos,span:Pos)->Self {
        Self{min:min.map(f64::from),turn:0,mirrored:false,span,
             hover:None,drag:None,ring_hover:None,spin:None,handle_scale:1.}
    }
    pub fn from_pose(pose:Pose)->Self {
        let mut scene=Self::from_box(pose.min,pose.span);
        scene.set_pose(pose);
        scene
    }
    pub fn selection(a:Pos,b:Pos)->Self {
        Self::from_box(std::array::from_fn(|i|a[i].min(b[i])),
                       std::array::from_fn(|i|(a[i]-b[i]).abs()+1))
    }
    pub fn for_clip(ray:Ray,span:Pos)->Self {
        let [x,_,z]=ray.dir;
        let len=x.hypot(z);
        let (x,z)=if len<1e-5 {(0.,1.)} else {(x/len,z/len)};
        let distance=8.+0.5*f64::from(span[0].max(span[2]));
        let base=Self::in_front(ray).min[1] as i32;
        let min=[(ray.eye[0]+x*distance).floor() as i32-span[0]/2,
                 base,(ray.eye[2]+z*distance).floor() as i32-span[2]/2];
        Self::from_box(min,span)
    }
    pub fn size(&self) -> V { size_for(self.turn,self.span) }
    pub fn pivot(&self) -> V {
        let extent=self.size();
        std::array::from_fn(|i| self.min[i]+extent[i]*0.5)
    }

    pub fn handle_pivot(&self)->V {self.spin.map_or_else(||self.pivot(),|s|s.pivot)}
    pub fn project_handles(&mut self,eye:V,view:&[f32;16],projection:&[f32;16],percent:u32) {
        // Vertical NDC radius 0.36 = 18% of viewport height. Camera-space
        // depth (not radial distance) avoids growing near the screen edges.
        let delta=minus(self.handle_pivot(),eye);
        let depth=-(0..3).map(|a|delta[a]*f64::from(view[4*a+2])).sum::<f64>()-f64::from(view[14]);
        let focal=f64::from(projection[5]).abs();
        self.handle_scale=if depth.is_finite() && depth>0.05 && focal.is_finite() && focal>1e-6 {
            depth*(0.0036*f64::from(percent))/(focal*gizmo::RADIUS)
        }else{0.};
        if self.handle_scale==0. {self.release();}
    }

    pub fn axis(&self) -> Option<usize> {
        self.spin.map(|s|s.hit.axis).or(self.ring_hover.map(|h|h.axis))
            .or(self.drag.map(|d|d.hit.axis)).or(self.hover.map(|h|h.axis))
    }
    pub fn dragging(&self) -> bool { self.drag.is_some() || self.spin.is_some() }
    pub fn press(&mut self) -> bool {
        if self.dragging() {return true;}
        if let Some(hit)=self.ring_hover {
            let Some(base)=self.pose() else {return false;};
            self.spin=Some(Spin::new(hit,base,self.pivot()));
            return true;
        }
        let Some(hit) = self.hover else {return false};
        self.drag=Some(Drag{hit,pivot:self.pivot()});
        true
    }
    // A lost window focus, a menu or a tool switch must not count as a click.
    pub fn release(&mut self) -> bool {
        let active=self.dragging();
        self.hover=None;
        self.ring_hover=None;
        self.drag=None;
        self.spin=None;
        active
    }
    pub fn finish(&mut self) -> bool {
        if let Some(s)=self.spin {
            if !s.moved {self.set_pose(s.base.rotated(s.hit.axis,1));}
        }
        self.release()
    }
    pub fn track_rings(&mut self,ray:Ray,only:Option<usize>) {
        if self.handle_scale==0. {return;}
        let ray=ray.handle_space(self.handle_pivot(),self.handle_scale);
        if let Some(spin)=self.spin.as_mut() {
            if let Some(pose)=spin.track_local(ray) {self.set_pose(pose);}
        } else {
            self.hover=None;
            self.ring_hover=gizmo::pick(ray,[0.;3],only);
        }
    }
    pub fn track(&mut self, ray: Ray) {
        if self.handle_scale==0. {return;}
        self.ring_hover=None;
        if let Some(Drag{hit,pivot})=self.drag {
            if let Some(s)=ray.projected(pivot,hit.axis) {
                let delta=(s-hit.along).round();
                if delta.abs()<=32.0 {
                    self.min[hit.axis]=pivot[hit.axis]-0.5*self.size()[hit.axis]+delta;
                }
            }
        } else {
            self.hover=ray.handle_space(self.pivot(),self.handle_scale).pick([0.;3])
                .map(|hit|Hit{axis:hit.axis,along:hit.along*self.handle_scale});
        }
    }

    pub fn corner(&self, mask: usize) -> V {
        let size=self.size();
        std::array::from_fn(|i| self.min[i]+if mask&(1<<i)!=0 {size[i]} else {0.0})
    }

    pub fn pose(&self) -> Option<Pose> {
        if !self.min.iter().all(|v| v.fract()==0.) { return None; }
        Pose::new(self.min.map(|v|v as i32),self.turn.into(),self.mirrored).map(|p|p.with_span(self.span))
    }
    pub fn orientation(&self,lang:crate::lang::Language) -> String {
        let yaw=90*u16::from(self.turn%4);
        let tilt=TILT_LABEL[(self.turn/4) as usize];
        let mirror=if self.mirrored {lang.text(" · espejo"," · mirrored")} else {""};
        if tilt.is_empty() {format!("Y{yaw}°{mirror}")}
        else {format!("Y{yaw}° {tilt}{mirror}")}
    }

    fn set_pose(&mut self,pose:Pose) {
        self.min=pose.min.map(f64::from);
        self.turn=pose.turn;
        self.mirrored=pose.mirrored;
        self.span=pose.span;
    }

    pub fn transform(&mut self, action:Action) {
        self.release();
        let Some(p)=self.pose() else {return;};
        match action {
            Action::Rotate(q)=>self.set_pose(p.rotated(1,q)),
            Action::Turn(axis,q) if axis<3=>self.set_pose(p.rotated(axis,q)),
            Action::Flip(a @ (0|2))=>self.set_pose(p.flipped(a)),
            Action::Move(axis,step) if axis<3=>{
                let next=shift(self.min,axis,f64::from(step));
                if Pose::new(next.map(|v|v as i32),self.turn.into(),self.mirrored).is_some() {
                    self.min=next;
                }
            }
            _=>{},
        }
    }
}

impl Pose {
    pub fn blocks(self) -> [(V,usize,u8);COUNT] {
        let cells = self.cells().map(|(p,m)| (p.map(f64::from),m));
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
    ([0,0,0],GOLD), ([0,0,1],0), ([0,0,2],0),
    ([4,0,0],0), ([4,0,1],0), ([4,0,2],0),
    ([0,1,1],0), ([0,2,1],0), ([4,1,1],0), ([4,2,1],0),
    ([0,3,1],LOG), ([1,3,1],1), ([2,3,1],2), ([3,3,1],1), ([4,3,1],LOG),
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
            let mut count=[0usize;MATERIALS];
            let cells=s.pose().unwrap().blocks();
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
            assert_eq!(count,[9,2,1,1,2]);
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

    fn sample()->Scene {
        Scene::in_front(Ray::new([-2.2,-58.4,3.3],[0.,0.,1.]).unwrap())
    }

    #[test]
    fn only_explicit_place_can_place() {
        for &(name,action) in CONTROLS {
            assert_eq!(parse(&format!("flab {name}")),Some(action));
            assert_eq!(action==Action::Request(Operation::Place),name=="place");
        }
        for bad in ["flab rotate 45","flab place now","flab place 1 2 3","flab flip y","flab undo 2"] {
            assert_eq!(parse(bad),Some(Action::Help));
        }
    }

    #[test]
    fn gold_corner_goes_clockwise_and_logs_turn_with_it() {
        let mut scene=sample();
        let origin=scene.pose().unwrap();
        let pivot=scene.pivot();
        for [dx,dz] in [[-2,-1],[1,-2],[2,1],[-1,2]] {
            let pose=scene.pose().unwrap();
            let (pos,m)=pose.cells()[0];
            assert_eq!(m,GOLD);
            assert_eq!(pos,[pivot[0].floor() as i32+dx,origin.min[1],pivot[2].floor() as i32+dz]);
            assert_eq!(scene.pivot(),pivot);
            assert_eq!(pose.names()[LOG],if dx.abs()==2 {"minecraft:oak_log[axis=x]"}
                                          else {"minecraft:oak_log[axis=z]"});
            scene.transform(Action::Rotate(1));
        }
        assert_eq!(scene.pose(),Some(origin));
    }

    #[test]
    fn every_mirror_reflects_in_world_coordinates_and_is_reversible() {
        for turn in 0..24 {
            for axis in [0,2] {
                let mut scene=sample();
                scene.turn=turn;
                let before=scene.pose().unwrap();
                let pivot=scene.pivot();
                scene.transform(Action::Flip(axis));
                assert_eq!(pivot,scene.pivot());
                for ((mut p,k),actual) in before.cells().into_iter().zip(scene.pose().unwrap().cells()) {
                    p[axis]=(2.*pivot[axis]) as i32-1-p[axis];
                    assert_eq!((p,k),actual);
                }
                scene.transform(Action::Flip(axis));
                assert_eq!(scene.pose(),Some(before));
            }
        }
    }

    #[test]
    fn ghost_and_plan_match_after_each_transform() {
        for turn in 0..24 {
            for mirror in [false,true] {
                let mut s=sample();
                s.turn=turn;
                if mirror {s.transform(Action::Flip(0));}
                s.transform(Action::Move(2,-1));
                let pose=s.pose().unwrap();
                let rebuilt=Pose::new(pose.min,pose.turn.into(),pose.mirrored).unwrap();
                let mut seen=std::collections::HashSet::new();
                for ((p,k,_),(dest,m)) in s.pose().unwrap().blocks().into_iter().zip(rebuilt.cells()) {
                    assert_eq!((p,k),(dest.map(f64::from),m));
                    assert!(seen.insert(dest));
                    for i in 0..3 {assert!(p[i]>=s.min[i] && p[i]<s.corner(7)[i]);}
                }
                assert_eq!(seen.len(),15);
            }
        }
    }

    #[test]
    fn rejects_invalid_packet_and_unsnapped_positions() {
        for bad in [i32::MAX,i32::MIN,-1,24] {assert!(Pose::new([0;3],bad,false).is_none());}
        for bad in [i32::MAX,i32::MIN,30_000_000] {assert!(Pose::new([bad;3],0,false).is_none());}
        let mut s=sample();
        for bad in [0.5,f64::NAN,f64::INFINITY] {s.min[0]=bad;assert!(s.pose().is_none());}
    }

    #[test]
    fn all_24_rotations_are_distinct_and_closed_under_world_quarter_turns() {
        let mut visited=std::collections::HashSet::new();
        for code in 0..24 {
            let p=Pose::new([-18,-60,33],code,false).unwrap();
            let rows=basis(p.turn,false);
            assert!(visited.insert(rows));
            for axis in 0..3 {
                let mut q=p;
                for n in 1..=4 {
                    q=q.rotated(axis,1);
                    assert_eq!(q,p.rotated(axis,n));
                }
                assert_eq!(q,p);
                let left=p.rotated(axis,3);
                assert_eq!(left.rotated(axis,1),p);
                let next=p.rotated(axis,1);
                let old=extent(p.turn);
                let new=extent(next.turn);
                for ((pos,mat),(dest,other)) in p.cells().into_iter().zip(next.cells()) {
                    let centred:Pos=std::array::from_fn(|i|2*(pos[i]-p.min[i])+1-old[i] as i32);
                    let [x,y,z]=centred;
                    let expected=match axis {0=>[x,z,-y],1=>[-z,y,x],_=>[y,-x,z]};
                    let actual:Pos=std::array::from_fn(|i|2*(dest[i]-next.min[i])+1-new[i] as i32);
                    assert_eq!(actual,expected);
                    assert_eq!(mat,other);
                }
            }
        }
        assert_eq!(visited.len(),24);
    }

    #[test]
    fn rolls_and_mirrors_keep_log_grain_parallel_to_the_beam() {
        for turn in 0..24 { for mirrored in [false,true] {
            let p=Pose::new([25,-60,7],turn,mirrored).unwrap();
            let logs:Vec<_>=p.cells().into_iter().filter(|c|c.1==LOG).map(|c|c.0).collect();
            let a=p.log_axis();
            assert_eq!(logs.len(),2);
            assert_eq!((logs[0][a]-logs[1][a]).abs(),4);
            assert_eq!(p.names()[LOG],format!("minecraft:oak_log[axis={}]",AXES[a].to_lowercase()));
            assert_eq!(p.blocks().iter().map(|b|b.2.count_ones()).sum::<u32>(),28);
        }}
    }

    #[test]
    fn arbitrary_sizes_respect_the_grid_and_have_no_drift() {
        for span in [[1,1,1],[4,5,8],[1,4,9],[3,6,2]] {
            for turn in 0..24 {for mirrored in [false,true] {
                let start=Pose::new([-12,-60,34],turn,mirrored).unwrap().with_span(span);
                let mut seen=std::collections::HashSet::new();
                for x in 0..span[0] {for y in 0..span[1] {for z in 0..span[2] {
                    let p=start.remap([x,y,z]);
                    assert!(seen.insert(p));
                    for i in 0..3 {assert!((0..start.output_size()[i]).contains(&(p[i]-start.min[i])));}
                }}}
                for a in 0..3 {
                    let q=start.rotated(a,1);
                    assert_eq!(q.rotated(a,3),start);
                }
            }}
        }
    }

    #[test]
    fn file_controls_use_fixed_slots_only() {
        for name in FILE_COMMANDS { for i in 1..=9 {
            assert!(matches!(parse(&format!("flab {name} {i}")),Some(Action::Library(_))));
        }}
        for bad in ["save 0","save 10","load -1","import schem ../x","overwrite 1 now","copy 1"] {
            assert_eq!(parse(&format!("flab {bad}")),Some(Action::Help));
        }
    }
}
