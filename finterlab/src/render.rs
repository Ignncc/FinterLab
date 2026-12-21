//! Per-view submissions. Geometry is discarded by the renderer every frame.
use mod_api::{
    ModelInstance, ModelRef, WorldDepth, WorldDrawContext, WorldLine, WorldQuad, WorldText,
};
use crate::scene::{shift, LOG, MATERIALS, Pos, Mode, Scene, V, AXES, TIP};

const PURPLE: u32 = 0xffbc94ff;
pub const AXIS_COLORS: [u32;3] = [0xffff6379,0xff53ee9b,0xff579dff];
const DEPTH: WorldDepth = WorldDepth::Tested;
const GHOST: u32 = 0x80ff_ffff;
pub const MODELS: [&str;MATERIALS] = [
    "minecraft:block/stone_bricks", "minecraft:block/oak_planks", "minecraft:block/diamond_block",
    "minecraft:block/gold_block", "minecraft:block/oak_log",
];
pub type Palette = [Option<ModelRef>;MATERIALS];

#[derive(Default, Clone, Copy)]
pub struct Report {
    pub frames: u32,
    pub copies: usize,
    pub missing: u8,
    pub rejected: u8,
    pub lines: usize,
    pub quads: usize,
    pub lines_error: bool,
    pub faces_error: bool,
    pub text_error: bool,
    pub no_camera: bool,
}

impl Report {
    pub fn failed(&self) -> bool {
        self.no_camera || self.missing!=0 || self.rejected!=0 ||
            self.lines_error || self.faces_error || self.text_error
    }
    pub fn details(&self) -> String {
        if self.no_camera {return "La cámara todavía no está disponible.".into();}
        if self.frames==0 {return "Esperando la primera vista del mundo.".into();}
        let mut s=format!("{} vistas · última entrega al motor · {} bloques · {} líneas · {} caras",
            self.frames,self.copies,self.lines,self.quads);
        for (i,id) in MODELS.iter().enumerate() {
            if self.missing & (1<<i)!=0 {s.push_str(&format!(" · falta {id}"));}
            if self.rejected & (1<<i)!=0 {s.push_str(&format!(" · rechazado {id}"));}
        }
        if self.lines_error {s.push_str(" · error de bordes");}
        if self.faces_error {s.push_str(" · error de caras");}
        if self.text_error {s.push_str(" · error de etiquetas");}
        s
    }
}

// The source oak_log is vertical. Rotate the whole unit cube about its centre.
// The engine culls in model space, so invert the face mapping too.
fn horizontal(copy:&mut ModelInstance, along_x:bool) {
    let (matrix, world_face)=if along_x {
        ([0.,1.,0.,0., -1.,0.,0.,1., 0.,0.,1.,0.],[4,5,2,3,1,0])
    } else {
        ([1.,0.,0.,0., 0.,0.,-1.,1., 0.,1.,0.,0.],[2,3,1,0,4,5])
    };
    copy.transform=matrix;
    let mask=copy.hidden_faces;
    copy.hidden_faces=0;
    for (local,world) in world_face.into_iter().enumerate() {
        if mask & (1<<world)!=0 { copy.hidden_faces|=1<<local; }
    }
}

fn arch(draw:&mut dyn WorldDrawContext, scene:&Scene, models:Palette, mode:Mode, r:&mut Report) {
    let color=if mode==Mode::Solid {0xffff_ffff} else {GHOST};
    let Some(pose)=scene.pose() else {r.no_camera=true;return;};
    let cells=pose.blocks();
    for (index,handle) in models.into_iter().enumerate() {
        let Some(model)=handle else {r.missing|=1<<index;continue};
        let mut batch=Vec::with_capacity(10);
        for &(p,material,hidden) in &cells {
            if material==index {
                let mut copy=ModelInstance::at(p,0xffff_ffff)
                    .with_hidden_faces(hidden).with_color(color);
                if index==LOG { horizontal(&mut copy,pose.along_x()); }
                batch.push(copy);
            }
        }
        // Ok means accepted for this view, not that any pixel was visible.
        if draw.draw_model_instances(model,&batch).is_ok() {r.copies+=batch.len();}
        else {r.rejected|=1<<index;}
    }
}

fn borders(scene:&Scene, lines:&mut Vec<WorldLine>) {
    // Emit each edge once, with short light ticks on the corners.
    for i in 0..8 {
        for axis in 0..3 {
            if i&(1<<axis)!=0 {continue;}
            let p=scene.corner(i);
            let q=scene.corner(i|(1<<axis));
            lines.push(WorldLine::new(p,q,PURPLE,2.2,DEPTH));
            for (a,k) in [(p,0.22),(q,-0.22)] {
                lines.push(WorldLine::new(a,shift(a,axis,k),0xfff0e5ff,3.8,DEPTH));
            }
        }
    }
}

fn surfaces(scene:&Scene,quads:&mut Vec<WorldQuad>) {
    // All six faces are double-sided. Keep the alpha low where they overlap.
    for axis in 0..3 {
        let a=1<<((axis+1)%3);
        let b=1<<((axis+2)%3);
        for i in [0,1<<axis] {
            let corners=[i,i|a,i|a|b,i|b].map(|m|scene.corner(m));
            quads.push(WorldQuad::new(corners,[0x249464ee,0x30ba99ff,0x209052f0][axis],DEPTH));
        }
    }
}

fn ring(center:V,axis:usize,r:f64)->[V;4] {
    [(-r,-r),(r,-r),(r,r),(-r,r)].map(|(a,b)|
        shift(shift(center,(axis+1)%3,a),(axis+2)%3,b))
}

fn arrows(scene:&Scene,lines:&mut Vec<WorldLine>,quads:&mut Vec<WorldQuad>) {
    let origin=scene.pivot();
    for axis in 0..3 {
        let selected=scene.axis()==Some(axis);
        let color=if selected {0xffffdb63} else {AXIS_COLORS[axis]};
        let neck=shift(origin,axis,TIP-0.42);
        let tip=shift(origin,axis,TIP);
        lines.push(WorldLine::new(origin,neck,color,if selected{6.0}else{4.0},DEPTH));
        let base=ring(neck,axis,if selected {0.17}else{0.13});
        let end=ring(tip,axis,0.009);
        quads.push(WorldQuad::new(base,color,DEPTH));
        for a in 0..4 {
            let b=(a+1)%4;
            quads.push(WorldQuad::new([base[a],base[b],end[b],end[a]],color,DEPTH));
        }
    }
}

fn obstruction(pos:Pos, lines:&mut Vec<WorldLine>) {
    let p=pos.map(|n|f64::from(n)-0.007);
    let corner=|mask:usize| std::array::from_fn(|i|
        if mask&(1<<i)==0 {p[i]} else {p[i]+1.014});
    for m in 0..8 {
        for a in 0..3 {
            if m&(1<<a)==0 {
                lines.push(WorldLine::new(corner(m),corner(m|(1<<a)),0xffff4958,4.2,DEPTH));
            }
        }
    }
}

pub fn draw_scene(draw:&mut dyn WorldDrawContext, scene:&Scene, mode:Mode, palette:Palette, blocked:Option<Pos>)->Report {
    let mut report=Report::default();
    if mode.models() { arch(draw,scene,palette,mode,&mut report); }
    let mut lines=Vec::new();
    let mut quads=Vec::new();
    if mode.faces() { surfaces(scene,&mut quads); }
    if mode.edges() { borders(scene,&mut lines); }
    if let Some(pos)=blocked {obstruction(pos,&mut lines);}
    if mode.axes() { arrows(scene,&mut lines,&mut quads); }
    if !quads.is_empty() {
        if draw.quads(&quads).is_ok() {report.quads=quads.len();}
        else {report.faces_error=true;}
    }
    if !lines.is_empty() {
        if draw.lines(&lines).is_ok() {report.lines=lines.len();}
        else {report.lines_error=true;}
    }
    if mode.axes() {
        for axis in 0..3 {
            let color=if scene.axis()==Some(axis) {0xffffdb63} else {AXIS_COLORS[axis]};
            let text=WorldText::new(shift(scene.pivot(),axis,TIP+0.23),AXES[axis],color,DEPTH)
                .scale(0.95).background();
            report.text_error|=draw.text(&text).is_err();
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Ray;
    fn fixture()->Scene {
        Scene::in_front(Ray::new([0.,65.,0.],[0.,0.,-1.]).unwrap())
    }

    #[test]
    fn boxes_have_twelve_edges_with_two_corner_ticks_each() {
        let mut lines=vec![];
        borders(&fixture(),&mut lines);
        assert_eq!(lines.len(),36);
        assert_eq!(lines.iter().filter(|l|l.color==PURPLE).count(),12);
        assert!(lines.iter().all(|l|l.from!=l.to && l.width>0.0));
    }

    #[test]
    fn all_sides_are_translucent_and_distinct() {
        let scene=fixture();
        let mut faces=vec![];
        surfaces(&scene,&mut faces);
        assert_eq!(faces.len(),6);
        for (i,face) in faces.iter().enumerate() {
            assert!((1..255).contains(&(face.color>>24)));
            let axis=i/2;
            let plane=scene.min[axis]+(i%2) as f64*scene.size()[axis];
            assert!(face.corners.iter().all(|v|v[axis]==plane));
            assert_ne!(face.corners[0],face.corners[2]);
        }
    }

    #[test]
    fn three_distinct_arrowheads_and_small_batches() {
        let mut lines=vec![];
        let mut faces=vec![];
        let scene=fixture();
        arrows(&scene,&mut lines,&mut faces);
        assert_eq!((lines.len(),faces.len()),(3,15));
        for a in 0..3 {
            assert_eq!(lines[a].color, AXIS_COLORS[a]);
            assert_eq!(lines[a].from,scene.pivot());
        }
        borders(&scene,&mut lines);
        surfaces(&scene,&mut faces);
        assert_eq!((lines.len(),faces.len()),(39,21));
    }

    #[test]
    fn transparent_copy_preserves_face_mask_and_tint() {
        let copy=ModelInstance::at([0.;3],0xffffffff).with_hidden_faces(7).with_color(GHOST);
        assert_eq!((copy.color>>24,copy.hidden_faces,copy.tint),(128,7,0xffffffff));
    }

    #[test]
    fn log_ends_and_local_masks_follow_the_world_axis() {
        for (x,faces) in [(true,[4,5,2,3,1,0]),(false,[2,3,1,0,4,5])] {
            for (local,&world) in faces.iter().enumerate() {
                let mut copy=ModelInstance::at([0.;3],0xffffffff).with_hidden_faces(1<<world);
                horizontal(&mut copy,x);
                assert_eq!(copy.hidden_faces,1<<local);
                let map=|[a,b,c]:[f32;3]|-> [f32;3] {
                    std::array::from_fn(|i| {
                        let m=&copy.transform[4*i..];
                        a*m[0]+b*m[1]+c*m[2]+m[3]
                    })
                };
                assert_eq!(map([0.5;3]),[0.5;3]);
                assert_eq!(map([0.5,1.,0.5]),if x {[1.,0.5,0.5]} else {[0.5,0.5,1.]});
                for n in 0..8 {
                    let corner=std::array::from_fn(|i| ((n>>i)&1) as f32);
                    assert!(map(corner).iter().all(|&v|v==0. || v==1.));
                }
            }
        }
    }

    #[test]
    fn blocked_cell_is_one_red_outline() {
        let mut lines=Vec::new();
        obstruction([25,-60,8],&mut lines);
        assert_eq!(lines.len(),12);
        assert!(lines.iter().all(|l|l.color==0xffff4958 && l.from!=l.to));
    }
}
