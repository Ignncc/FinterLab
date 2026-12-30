//! Per-view submissions. Geometry is discarded by the renderer every frame.
use mod_api::{
    ModelInstance, ModelRef, WorldDepth, WorldDrawContext, WorldLine, WorldQuad, WorldText,
};
use crate::survival::{View,Mark};
use crate::outline::{self,Display};
use crate::sections::{Camera,Frustum,Geometry,Grid,Mapping,Shape,SIDE};
use crate::blueprint::Blueprint;
use crate::gizmo::{self,RADIUS,SEGMENTS};
use crate::scene::{shift, LOG, MATERIALS, Pos, Mode, Scene, V, AXES, TIP};

const PURPLE: u32 = 0xffbc94ff;
pub const AXIS_COLORS: [u32;3] = [0xffff6379,0xff53ee9b,0xff579dff];
const DEPTH: WorldDepth = WorldDepth::Tested;
// Interaction handles form a separate foreground layer. Keep depth testing for
// the selection itself and keep picking on the original pivot and radii.
const HANDLES: WorldDepth = WorldDepth::ThroughWalls;
const GHOST: u32 = 0x80ff_ffff;
// The guide is brighter than the creative preview. Preserve the expected
// texture even when a different, real block shares its position.
const GUIDE_MISSING_ALPHA:u32=0xb0;
const GUIDE_WRONG_ALPHA:u32=0xe8;
const GUIDE_UNKNOWN_ALPHA:u32=0x90;
const CONFLICT_COLOR:u32=0xffff626b;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Opacity(u32);
impl Default for Opacity {fn default()->Self{Self(100)}}
impl Opacity {
    pub fn from_setting(value:Option<f64>)->Self {
        Self(value.filter(|v|v.is_finite()).map_or(100,|v|v.round().clamp(25.,150.) as u32))
    }
    fn alpha(self,alpha:u32)->u32 {(alpha*self.0/100).clamp(1,255)}
    fn color(self,color:u32,alpha:u32)->u32 {(color&0x00ff_ffff)|(self.alpha(alpha)<<24)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Settings {
    pub solid:bool, pub faces:bool, pub frustum:bool, pub opacity:Opacity,
    pub gizmo_size:u32,
    pub outline:outline::Options,
}
impl Default for Settings {
    fn default()->Self {Self{solid:true,faces:true,frustum:true,opacity:Opacity::default(),gizmo_size:100,outline:Default::default()}}
}
impl Settings {
    pub fn register(r:&mut dyn mod_api::Registrar) {
        use mod_api::SettingSpec;
        outline::Options::register(r);
        for spec in [
            SettingSpec::choice("render_mode","setting.finterlab.mode",["setting.finterlab.solid","setting.finterlab.hologram"],0),
            SettingSpec::toggle("face_culling","setting.finterlab.faces",true),
            SettingSpec::toggle("frustum_culling","setting.finterlab.frustum",true),
            SettingSpec::range("ghost_strength","setting.finterlab.ghost_strength",25.,150.,5.,100.),
            SettingSpec::range("gizmo_size","setting.finterlab.gizmo_size",60.,140.,10.,100.),
        ] {let _=r.register_setting(spec);}
        let _=r.show_setting_when_choice("ghost_strength","render_mode",mod_api::SettingValue::Choice(1));
    }
    pub fn read(host:&dyn mod_api::ClientHost)->Self {
        Self{
            outline:outline::Options::read(host),
            solid:host.setting_choice("render_mode")!=Some(1),
            faces:host.setting_bool("face_culling").unwrap_or(true),
            frustum:host.setting_bool("frustum_culling").unwrap_or(true),
            opacity:Opacity::from_setting(host.setting_f64("ghost_strength")),
            gizmo_size:host.setting_f64("gizmo_size").filter(|v|v.is_finite())
                .map_or(100,|v|v.round().clamp(60.,140.) as u32),
        }
    }
    pub fn strength(self)->u32 {self.opacity.0}
    pub fn solid_for(self,mode:Mode,pinned:bool)->bool {
        if pinned {self.solid}else{match mode {Mode::Solid=>true,Mode::Ghost=>false,_=>self.solid}}
    }
}
pub const MODELS: [&str;MATERIALS] = [
    "minecraft:block/stone_bricks", "minecraft:block/oak_planks", "minecraft:block/diamond_block",
    "minecraft:block/gold_block", "minecraft:block/oak_log",
];
pub type Palette = [Option<ModelRef>;MATERIALS];

#[derive(Default, Clone, Copy)]
pub struct Report {
    pub frames: u32,
    pub copies: usize,
    pub interior:usize,
    pub sampled:usize,
    pub approximate:usize,
    pub incompatible:bool,
    pub missing: u8,
    pub rejected: u8,
    pub lines: usize,
    pub quads: usize,
    pub lines_error: bool,
    pub faces_error: bool,
    pub text_error: bool,
    pub no_camera: bool,
    pub conflicts_hidden: usize,
    pub outlines_partial:bool,
    pub excluded:usize,
    pub culled_sections:usize,
    pub pending:usize,
    pub batches:usize,
    pub instances:usize,
    pub masked:usize,
}

impl Report {
    pub fn accounted(&self)->usize {self.copies+self.excluded+self.sampled}
    pub fn metrics(&self,lang:crate::lang::Language)->String {
        format!("{} {} · {} {} · {} {} · {} {} · {} {}",
            self.instances,lang.text("instancias","instances"),self.batches,lang.text("lotes","batches"),
            self.masked,lang.text("lados enmascarados","masked sides"),
            self.culled_sections,lang.text("secciones fuera de cámara","offscreen sections"),
            self.pending,lang.text("secciones por preparar","sections pending"))
    }
    pub fn failed(&self) -> bool {
        self.no_camera || self.incompatible || self.missing!=0 || self.rejected!=0 ||
            self.lines_error || self.faces_error || self.text_error
    }
    pub fn details(&self,lang:crate::lang::Language) -> String {
        if self.no_camera {return lang.text("La cámara todavía no está disponible.","Camera not available yet.").into();}
        if self.frames==0 {return lang.text("Esperando la primera vista del mundo.","Waiting for the first world frame.").into();}
        let mut s=format!("{} {} · {} {} · {} {} · {} {}",self.frames,
            lang.text("vistas · última entrega al motor","frames · last submission"),
            self.copies,lang.text("bloques","blocks"),self.lines,lang.text("líneas","lines"),self.quads,lang.text("caras","faces"));
        for (i,id) in MODELS.iter().enumerate() {
            if self.missing & (1<<i)!=0 {s.push_str(&format!(" · {} {id}",lang.text("falta","missing")));}
            if self.rejected & (1<<i)!=0 {s.push_str(&format!(" · {} {id}",lang.text("rechazado","rejected")));}
        }
        if self.interior>0 {s.push_str(&format!(" · {} {} · {} {}",self.copies.saturating_sub(self.interior),
            lang.text("visibles","visible"),self.interior,lang.text("interiores omitidos","interior blocks skipped")));}
        if self.sampled>0 {s.push_str(&format!(" · {} · {} {}",lang.text("vista reducida","partial preview"),
            self.sampled,lang.text("fuera de muestra","outside sample")));}
        if self.approximate>0 {s.push_str(&format!(" · {} {}",self.approximate,lang.text("aproximados solo en pantalla","approximate previews")));}
        if self.conflicts_hidden>0 {s.push_str(&format!(" · {} {}",self.conflicts_hidden,lang.text("conflictos lejanos sin marcar","distant conflicts hidden")));}
        if self.outlines_partial {s.push_str(lang.text(" · contornos parciales"," · partial outlines"));}
        if self.incompatible {s.push_str(lang.text(" · vista incompleta"," · incomplete preview"));}
        if self.lines_error {s.push_str(lang.text(" · error de bordes"," · edge error"));}
        if self.faces_error {s.push_str(lang.text(" · error de caras"," · face error"));}
        if self.text_error {s.push_str(lang.text(" · error de etiquetas"," · label error"));}
        if self.instances+self.excluded+self.pending>0 {s.push_str(" · ");s.push_str(&self.metrics(lang));}
        s
    }
}

// Horizon exposes depth testing but no per-instance polygon offset. Apply
// one uniform scale about the camera to a whole layer. The x/z and y/z
// ratios stay fixed, and neighbouring blocks still share their vertices.
// Dyadic factors also give the local model matrix an exact f32 scale.
const GHOST_LAYER:f64=1./4096.;
const FACE_LAYER:f64=2./4096.;
const EDGE_LAYER:f64=3./4096.;

fn towards_camera(p:V,eye:V,amount:f64)->V {
    std::array::from_fn(|i|p[i]+(eye[i]-p[i])*amount)
}
pub(crate) fn bias_edge(p:V,eye:V)->V {towards_camera(p,eye,EDGE_LAYER)}

fn offset_model(copy:&mut ModelInstance,eye:V) {
    copy.origin=towards_camera(copy.origin,eye,GHOST_LAYER);
    // Include local translation when the log has been turned on its side.
    for value in &mut copy.transform {*value*=(1.-GHOST_LAYER) as f32;}
}

fn offset_selection(lines:&mut [WorldLine],quads:&mut [WorldQuad],eye:V) {
    for line in lines {
        line.from=towards_camera(line.from,eye,EDGE_LAYER);
        line.to=towards_camera(line.to,eye,EDGE_LAYER);
    }
    for quad in quads {
        for p in &mut quad.corners {*p=towards_camera(*p,eye,FACE_LAYER);}
    }
}

// The engine culls faces by their baked local `cull` side, while neighbour
// scans produce world directions. Derive the mapping from the instance's final
// transform so rotated logs, stairs, trapdoors and connected parts hide exactly
// the faces that touch a solid neighbour.
const FACE_NORMAL: [[f32;3];6] = [
    [0.,-1.,0.], [0.,1.,0.], [0.,0.,-1.], [0.,0.,1.], [-1.,0.,0.], [1.,0.,0.],
];

fn world_face(t:&[f32;12],local:usize)->usize {
    let [x,y,z]=FACE_NORMAL[local];
    let dir=[t[0]*x+t[1]*y+t[2]*z, t[4]*x+t[5]*y+t[6]*z, t[8]*x+t[9]*y+t[10]*z];
    let mut best=(0usize,0f32);
    for (axis,&v) in dir.iter().enumerate() {
        if v.abs()>best.1 {best=(axis,v.abs());}
    }
    match (best.0,dir[best.0]<0.) {
        (0,true)=>4, (0,false)=>5,
        (1,true)=>0, (1,false)=>1,
        (2,true)=>2, _=>3,
    }
}

fn local_hidden(world_mask:u8,t:&[f32;12])->u8 {
    if world_mask==0 {return 0;}
    let mut hidden=0;
    for local in 0..6 {
        if world_mask & (1<<world_face(t,local))!=0 {hidden|=1<<local;}
    }
    hidden
}

// The source oak_log is vertical. Rotate the whole unit cube about its centre.
fn horizontal(copy:&mut ModelInstance, along_x:bool) {
    copy.transform=if along_x {
        [0.,1.,0.,0., -1.,0.,0.,1., 0.,0.,1.,0.]
    } else {
        [1.,0.,0.,0., 0.,0.,-1.,1., 0.,1.,0.,0.]
    };
}

fn arch(draw:&mut dyn WorldDrawContext, scene:&Scene, models:Palette, solid:bool, eye:V, r:&mut Report,settings:Settings,batch:&mut Vec<ModelInstance>) {
    let color=if solid {0xffff_ffff} else {settings.opacity.color(GHOST,GHOST>>24)};
    let Some(pose)=scene.pose() else {r.no_camera=true;return;};
    let cells=pose.blocks();
    for (index,handle) in models.into_iter().enumerate() {
        let Some(model)=handle else {r.missing|=1<<index;continue};
        batch.clear();
        for &(p,material,hidden) in &cells {
            if material==index {
                let mut copy=ModelInstance::at(p,0xffff_ffff).with_color(color);
                if index==LOG && pose.log_axis()!=1 {horizontal(&mut copy,pose.log_axis()==0);}
                if settings.faces {copy.hidden_faces=local_hidden(hidden,&copy.transform);}
                r.masked+=copy.hidden_faces.count_ones() as usize;
                offset_model(&mut copy,eye);
                batch.push(copy);
            }
        }
        // Ok means accepted for this view, not that any pixel was visible.
        if draw.draw_model_instances(model,batch).is_ok() {r.copies+=batch.len();r.instances+=batch.len();r.batches+=1;}
        else {r.rejected|=1<<index;}
    }
}

// Register common construction models once. Never treat opaque BlockState ordinals
// as runtime model IDs. A missing model uses a coloured visual proxy only.
const BOOKSHELF:&str="minecraft:block/chiseled_bookshelf_inventory";
pub fn model_paths()->Vec<String> {
    let mut paths=std::collections::BTreeSet::from(MODELS.map(str::to_owned));
    paths.extend([crate::special::CHEST,crate::special::LECTERN,BOOKSHELF].map(str::to_owned));
    for name in "stone cobblestone mossy_cobblestone mossy_stone_bricks cracked_stone_bricks smooth_stone bricks granite polished_granite andesite polished_andesite diorite polished_diorite bedrock dirt coarse_dirt grass_block gravel sand sandstone smooth_sandstone red_sandstone glass tinted_glass iron_block emerald_block netherite_block copper_block coal_block redstone_block lapis_block quartz_block smooth_quartz amethyst_block obsidian netherrack nether_bricks blackstone polished_blackstone basalt deepslate cobbled_deepslate deepslate_bricks deepslate_tiles tuff calcite terracotta prismarine prismarine_bricks dark_prismarine sea_lantern glowstone snow_block ice packed_ice end_stone end_stone_bricks purpur_block".split_whitespace() {
        paths.insert(format!("minecraft:block/{name}"));
    }
    for base in ["oak","spruce","birch","jungle","acacia","dark_oak","cherry","mangrove","pale_oak"] {
        for suffix in ["planks","log","wood","stairs","stairs_inner","stairs_outer","slab","slab_top","leaves","trapdoor_bottom","trapdoor_top","trapdoor_open","fence_post","fence_side"] {
            paths.insert(format!("minecraft:block/{base}_{suffix}"));
        }
        paths.insert(format!("minecraft:block/stripped_{base}_log"));
        paths.insert(format!("minecraft:block/stripped_{base}_wood"));
    }
    for base in ["stone","cobblestone","stone_brick","brick","quartz","sandstone",
                 "nether_brick","deepslate_brick","deepslate_tile","cobbled_deepslate"] {
        for suffix in ["stairs","stairs_inner","stairs_outer","slab","slab_top"] {
            paths.insert(format!("minecraft:block/{base}_{suffix}"));
        }
    }
    for base in ["cobblestone","mossy_cobblestone","stone_brick","mossy_stone_brick","granite","diorite","andesite","sandstone","red_sandstone","brick","prismarine","nether_brick","red_nether_brick","blackstone","polished_blackstone","polished_blackstone_brick","cobbled_deepslate","polished_deepslate","deepslate_brick","deepslate_tile","tuff","polished_tuff","tuff_brick","mud_brick","end_stone_brick","resin_brick"] {
        for suffix in ["wall_post","wall_side","wall_side_tall"] {
            paths.insert(format!("minecraft:block/{base}_{suffix}"));
        }
    }
    for base in ["nether_brick","crimson","warped","bamboo"] {
        for part in ["post","side"] {paths.insert(format!("minecraft:block/{base}_fence_{part}"));}
    }
    for base in ["oak","spruce","birch","jungle","acacia","dark_oak","cherry","mangrove","pale_oak",
        "bamboo","crimson","warped","iron"] {
        for half in ["bottom","top"] {for hinge in ["left","right"] {for open in ["","_open"] {
            paths.insert(format!("minecraft:block/{base}_door_{half}_{hinge}{open}"));
        }}}
        for suffix in ["bottom","top","open"] {
            paths.insert(format!("minecraft:block/{base}_trapdoor_{suffix}"));
        }
    }
    // Small decorations and plants from the installed resource pack.
    for id in "short_grass fern vine azalea_leaves flowering_azalea_leaves moss_block honeycomb_block pumpkin crafting_table bookshelf furnace ladder lantern soul_lantern flower_pot potted_red_tulip potted_poppy potted_fern potted_dandelion red_tulip poppy cornflower dandelion oxeye_daisy polished_calcite polished_calcite_bricks cinnabar_bricks pearlescent_froglight".split_whitespace(){
        paths.insert(format!("minecraft:block/{id}"));
    }
    for dye in ["white","light_gray","gray","black","brown","red","orange","yellow","lime",
                "green","cyan","light_blue","blue","purple","magenta","pink"] {
        for suffix in ["wool","carpet","concrete","terracotta","stained_glass","stained_glass_pane_post","stained_glass_pane_side","stained_glass_pane_noside"] {
            paths.insert(format!("minecraft:block/{dye}_{suffix}"));
        }
    }
    for suffix in ["post","side","noside"] {
        paths.insert(format!("minecraft:block/glass_pane_{suffix}"));
    }
    paths.into_iter().collect()
}

struct Part {
    group:usize,
    model:ModelInstance,
    // Source neighbourhood -> final local cull sides, once per palette part.
    masks:[u8;64],
}
impl Part {
    fn new(group:usize,mut model:ModelInstance,turn:usize,map:Mapping)->Self {
        rotate_y(&mut model,turn);
        let bits:[u8;6]=std::array::from_fn(|i|local_hidden(map.world_mask(1<<i),&model.transform));
        let mut masks=[0;64];
        for i in 1usize..64 {masks[i]=masks[i&(i-1)]|bits[i.trailing_zeros() as usize];}
        // The camera bias has a constant linear component, even on a drag.
        offset_model(&mut model,[0.;3]);
        Self{group,model,masks}
    }
    fn instance(&self,origin:V,mask:u8,color:u32)->ModelInstance {
        let mut copy=self.model;
        copy.origin=origin;
        copy.hidden_faces=self.masks[mask as usize];
        copy.color=color;
        copy
    }
}
struct Style { primary:Part, details:Vec<Part>, approximate:bool }

#[derive(Clone,Copy,PartialEq)]
struct FrameKey {
    camera:Camera, layer:Option<i32>, remaining:usize, lines:usize, opacity:Opacity, placing:bool,
    errors_only:bool, tint_revision:u64,
}

#[derive(Default)]
struct Frame {
    last:Option<(FrameKey,Report)>,
    batches:Vec<Vec<ModelInstance>>,
    active:Vec<usize>,
    reserved:usize,
    conflicts:Conflicts,
}
impl Frame {
    fn reset(&mut self) {
        self.last=None;
        for i in self.active.drain(..) {self.batches[i].clear();}
        self.conflicts.nearest.clear();
        self.conflicts.hidden=0;
    }
    fn push(&mut self,part:&Part,at:V,mask:u8,color:u32,r:&mut Report){
        let instance=part.instance(at,mask,color);
        r.masked+=instance.hidden_faces.count_ones() as usize;
        let batch=&mut self.batches[part.group];
        if batch.is_empty(){self.active.push(part.group);}
        let old=batch.capacity();
        batch.push(instance);
        self.reserved+=batch.capacity()-old;
    }
}

pub struct Prepared {
    pub pose:crate::scene::Pose,
    pub error:Option<String>,
    map:Mapping,
    faces:bool,
    shapes:Vec<Shape>,
    styles:Vec<Style>,
    grid:Option<Grid>,
    slice:Option<Grid>,
    models:Vec<ModelRef>,
    frame:Frame,
    actors:Vec<(V,Option<usize>)>,
    outline:outline::Cache,
    errors_only:bool,
}

impl Prepared {
    fn new(pose:crate::scene::Pose,pinned:bool,faces:bool)->Self {
        Self{pose,error:None,map:Mapping::new(pose,pinned),faces,shapes:vec![],styles:vec![],
            grid:None,slice:None,models:vec![],frame:Frame::default(),actors:vec![],outline:Default::default(),errors_only:false}
    }
    pub fn set_faces(&mut self,faces:bool){
        if self.faces!=faces {
            self.faces=faces;
            self.grid=None;
            self.slice=None;
            self.frame.last=None;
        }
    }
    pub fn matches(&self,p:crate::scene::Pose)->bool {
        self.pose.turn==p.turn && self.pose.mirrored==p.mirrored && self.pose.span==p.span
    }
    pub fn patch(&mut self,guide:&View,changed:&[Pos]){
        if changed.is_empty(){return;}
        self.outline.patch(guide,changed);
        if self.error.is_some(){return;}
        self.frame.last=None;
        let geo=Geometry{clip:&guide.clip,shapes:&self.shapes,guide:Some(guide),hidden:&[],faces:self.faces};
        for g in [&mut self.grid,&mut self.slice].into_iter().flatten(){g.patch(&geo,changed);}
    }
    pub fn retire(&mut self,clip:&Blueprint,hidden:&[u64],changed:&[Pos]){
        if changed.is_empty() || self.error.is_some(){return;}
        self.frame.last=None;
        if let Some(grid)=&mut self.grid {
            let geo=Geometry{clip,shapes:&self.shapes,guide:None,hidden,faces:self.faces};
            grid.patch(&geo,changed);
        }
    }
    pub fn restore_preview(&mut self){
        self.frame.reset();
        self.grid=None;
    }
}

fn model_name(name:&str)->Option<String> {
    if let Some(model)=crate::special::model(name){return Some(model.into());}
    let id=name.split('[').next()?.strip_prefix("minecraft:")?;
    // The world model needs six extra slot models. Use the complete empty
    // item model from the active pack for a single instance instead.
    if id=="chiseled_bookshelf" {return Some(BOOKSHELF.into());}
    if id.ends_with("_door") {
        let half=if name.contains("half=upper") {"top"}else{"bottom"};
        let hinge=if name.contains("hinge=right") {"right"}else{"left"};
        let open=if name.contains("open=true") {"_open"}else{""};
        return Some(format!("minecraft:block/{id}_{half}_{hinge}{open}"));
    }
    if id.ends_with("_slab") && name.contains("type=double") {
        let base=id.strip_suffix("_slab")?;
        let full=match base {
            "oak"|"spruce"|"birch"|"jungle"|"acacia"|"dark_oak"|"cherry"|"mangrove"|"pale_oak" =>
                format!("{base}_planks"),
            "stone_brick"|"nether_brick"|"deepslate_brick"|"deepslate_tile" => format!("{base}s"),
            "brick"=>"bricks".into(), "quartz"=>"quartz_block".into(),
            other=>other.to_owned(),
        };
        return Some(format!("minecraft:block/{full}"));
    }
    let variant=if id.ends_with("_slab") && name.contains("type=top") {"_top"}
        else if id.ends_with("_stairs") && name.contains("shape=inner") {"_inner"}
        else if id.ends_with("_stairs") && name.contains("shape=outer") {"_outer"}
        else if id.ends_with("_trapdoor") {
            if name.contains("open=true") {"_open"}
            else if name.contains("half=top") {"_top"} else {"_bottom"}
        } else if id.ends_with("glass_pane") || id.ends_with("_fence") || id.ends_with("_wall") {"_post"} else {""};
    Some(format!("minecraft:block/{id}{variant}"))
}

fn orient_model(copy:&mut ModelInstance,name:&str) {
    if name.starts_with("minecraft:chiseled_bookshelf[") {
        rotate_y(copy,crate::special::turns(name,BOOKSHELF));
        return;
    }
    if let Some(model)=crate::special::model(name){
        rotate_y(copy,crate::special::turns(name,model));
        return;
    }
    if name.contains("axis=x") || name.contains("axis=z") {horizontal(copy,name.contains("axis=x"));}
    let stair=name.contains("_stairs[");
    let trapdoor=name.contains("_trapdoor[");
    let door=name.contains("_door[");
    if !stair && !trapdoor && !door {return;}
    // Standalone stairs ascend east. Trapdoor open models face north.
    let top=stair && name.contains("half=top");
    if top {
        copy.transform=[1.,0.,0.,0., 0.,-1.,0.,1., 0.,0.,-1.,1.];
    }
    let mut turns=if name.contains("facing=north") {3} else if name.contains("facing=west"){2}
        else if name.contains("facing=south"){1} else {0};
    if trapdoor {turns=(turns+1)%4;}
    if door && name.contains("open=true") {
        turns=(turns+if name.contains("hinge=right"){3}else{1})%4;
    }
    if stair && (name.contains("shape=inner") || name.contains("shape=outer")) {
        if name.contains("_left") {turns=(turns+3)%4;}
        if top {turns=(turns+1)%4;}
    }
    rotate_y(copy,turns);
}

fn rotate_y(copy:&mut ModelInstance,turns:usize) {
    for _ in 0..turns {
        let a=copy.transform;
        copy.transform=[-a[8],-a[9],-a[10],1.-a[11], a[4],a[5],a[6],a[7], a[0],a[1],a[2],a[3]];
    }
}

// The canonical, already rotated/mirrored state controls all four sides.
// Use the north-facing side and end cap from the active resource pack.
#[cfg(test)]
fn pane_connections(name:&str)->[bool;4] {
    ["north","east","south","west"].map(|k|crate::survival::prop(name,k)==Some("true"))
}

fn connected_models(name:&str)->Option<Vec<(String,usize)>> {
    let id=name.split('[').next()?.strip_prefix("minecraft:")?;
    let mut parts=Vec::new();
    let path=|suffix:&str|format!("minecraft:block/{id}_{suffix}");
    let prop=crate::survival::prop;
    let pane=id.ends_with("glass_pane");
    let fence=id.ends_with("_fence");
    let wall=id.ends_with("_wall");
    if !pane && !fence && !wall{return None;}
    if !wall || prop(name,"up")!=Some("false"){parts.push((path("post"),0));}
    for (turn,key) in ["north","east","south","west"].into_iter().enumerate() {
        let suffix=if pane {Some(if prop(name,key)==Some("true"){"side"}else{"noside"})}
            else if fence {if prop(name,key)==Some("true"){Some("side")}else{None}}
            else {match prop(name,key){Some("low")=>Some("side"),Some("tall")=>Some("side_tall"),_=>None}};
        if let Some(suffix)=suffix {parts.push((path(suffix),turn));}
    }
    if parts.is_empty(){parts.push((path("post"),0));}
    Some(parts)
}

fn detail_group(model:ModelRef,groups:&mut std::collections::HashMap<ModelRef,usize>,
               models:&mut Vec<ModelRef>)->usize {
    *groups.entry(model).or_insert_with(||{
        let index=models.len();
        models.push(model);
        index
    })
}

#[cfg(test)]
fn pane_parts(copy:ModelInstance,groups:[usize;4])->[(usize,ModelInstance);4] {
    std::array::from_fn(|turns|{
        let mut part=copy;
        rotate_y(&mut part,turns);
        (groups[turns],part)
    })
}

#[cfg(test)]
fn occluded(clip:&crate::blueprint::Blueprint,full:&[bool],at:Pos)->u8 {
    hidden_by_neighbours(clip,full,at,None)
}
#[cfg(test)]
fn hidden_by_neighbours(clip:&Blueprint,full:&[bool],at:Pos,glass:Option<usize>)->u8 {
    let shapes:Vec<_>=full.iter().enumerate().map(|(i,&opaque)|if opaque {Shape::Full}
        else if glass==Some(i+1){Shape::Glass}else{Shape::Other}).collect();
    Geometry{clip,shapes:&shapes,guide:None,hidden:&[],faces:true}.test_mask(at)
}

pub fn prepare(host:&dyn mod_api::ClientHost,clip:&Blueprint,pose:crate::scene::Pose,
               pinned:bool,faces:bool,previous:Option<Prepared>)->Prepared {
    use mod_api::{HostBlockStates,Identifier};
    let mut out=Prepared::new(pose,pinned,faces);
    let map=out.map;
    let oriented;
    let rotated=!pinned && (pose.turn!=0 || pose.mirrored);
    let palette=if rotated {
        // Keep source indices stable. Never allocate a second volume just to
        // show a gizmo turn. Placement still uses the strict server resolver.
        oriented=match crate::clipboard::resolve_preview(host,clip,pose).and_then(|states|states.into_iter()
            .map(|s|host.block_state_string(s).ok_or_else(||"No se pudo recuperar un estado.".to_owned()))
            .collect::<Result<Vec<_>,_>>()) {
            Ok(names)=>names,
            Err(e)=>{out.error=Some(e);return out;}
        };
        &oriented
    }else{&clip.palette};
    let facts=host.block_states();
    let assets=host.render_assets();
    // A palette can contain hundreds of combinations of the same wall,
    // pane or door parts. Resolve each path at most once per preparation.
    let mut resolved=std::collections::HashMap::new();
    let mut lookup=|path:&str|{
        if let Some(&handle)=resolved.get(path){return handle;}
        let handle=Identifier::parse(path).ok().and_then(|id|assets.model(&id).ok());
        resolved.insert(path.to_owned(),handle);
        handle
    };
    let mut groups=std::collections::HashMap::new();
    for name in palette {
        let state=host.block_state_id(name);
        // Resolve every required part together. If one is missing, keep
        // the original fallback and report an approximate representation.
        let requested=connected_models(name);
        let multipart=requested.as_ref().and_then(|parts|parts.iter().map(|(path,turn)|
            Some((lookup(path)?,*turn))).collect::<Option<Vec<_>>>());
        let primary=multipart.as_ref().and_then(|parts|parts.first());
        let path=if primary.is_none(){model_name(name)}else{None};
        let shelf=path.as_deref()==Some(BOOKSHELF);
        let model=primary.map(|p|p.0).or_else(||path.as_deref().and_then(&mut lookup));
        let primary_turn=primary.map_or(0,|p|p.1);
        let proxy=model.is_none();
        let special=crate::special::model(name);
        let Some(handle)=model.or_else(||if shelf {lookup("minecraft:block/bookshelf")}else{None})
            .or_else(||if special.is_some() || shelf {lookup("minecraft:block/oak_planks")}else{None})
            .or_else(||lookup("minecraft:block/white_concrete"))
            .or_else(||lookup(MODELS[0])) else {
            out.error=Some("Falta el modelo de reserva de la vista previa.".into());return out;
        };
        let color=if (proxy && special.is_none() && !shelf) || name.contains("grass_block") || name.contains("_leaves") {
            state.and_then(|s|facts.map_color(s)).filter(|&v|v>0 && v<64)
                .and_then(|v|facts.map_color_rgba(v*4+2))
                .map(|[r,g,b,_]|u32::from_be_bytes([255,r,g,b]))
                .unwrap_or(if proxy {0xffaab3bd}else{0xff91bd59})
        } else {0xffff_ffff};
        let approx=proxy || special==Some(crate::special::CHEST) || name.contains("has_book=true")
            || (shelf && name.contains("_occupied=true"))
            || (requested.is_some() && multipart.is_none()) || name.contains("shape=inner")
            || name.contains("shape=outer") || name.contains("_trapdoor[")
            || name.contains("waterlogged=true") || name.contains("snowy=true");
        // Multiple orientations of one material share a draw submission.
        let group=detail_group(handle,&mut groups,&mut out.models);
        let mut copy=ModelInstance::at([0.;3],if proxy {0xffff_ffff}else{color})
            .with_color(if proxy {color}else{0xffff_ffff});
        if proxy && let Some(path)=special {
            // Keep the silhouette even if a resource pack invalidates the model.
            let part=|[x,y,z]:[f32;3],[w,h,d]:[f32;3]|{
                let mut piece=copy;
                piece.transform=[w,0.,0.,x, 0.,h,0.,y, 0.,0.,d,z].map(|v|v/16.);
                let mut part=Part::new(group,piece,crate::special::turns(name,path),map);
                part.masks=[0;64]; // inset faces never touch an adjacent cell
                part
            };
            let (primary,details)=if path==crate::special::CHEST {
                (part([1.,0.,1.],[14.,9.,14.]),vec![part([1.,9.,1.],[14.,5.,14.]),part([7.,8.,15.],[2.,4.,1.])])
            }else{
                (part([4.,2.,4.],[8.,11.,8.]),vec![part([0.;3],[16.,2.,16.]),part([0.,13.,2.],[16.,2.,12.])])
            };
            out.styles.push(Style{primary,details,approximate:true});
        }else{
            if !proxy {orient_model(&mut copy,name);}
            let primary=Part::new(group,copy,primary_turn,map);
            let details=multipart.as_ref().map(|parts|parts.iter().skip(1).map(|(model,turn)|
                Part::new(detail_group(*model,&mut groups,&mut out.models),copy,*turn,map)).collect())
                .unwrap_or_default();
            out.styles.push(Style{primary,details,approximate:approx});
        }
        let glass=name=="minecraft:glass" || name=="minecraft:tinted_glass" || name.ends_with("_stained_glass");
        let shape=if proxy {Shape::Other}else if glass {Shape::Glass}
            else if state.and_then(|s|facts.is_solid_render(s))==Some(true) {Shape::Full}else{Shape::Other};
        out.shapes.push(shape);
        out.outline.shape(shape,if shape==Shape::Other {
            state.and_then(|s|facts.collision(s))
        }else{None});
    }
    out.frame.batches.resize_with(out.models.len(),Vec::new);
    if !pinned {
        use crate::blueprint::Decoration;
        for actor in clip.actors.iter().take(128) {
            let transformed;
            let a=if rotated {
                transformed=match actor.transform(crate::scene::Pose{min:[0;3],..pose}) {
                    Ok(value)=>value,Err(e)=>{out.error=Some(e.into());return out;}
                };
                &transformed
            }else{actor};
            let face=match &a.detail {
                Some(Decoration::Painting{facing,..})=>Some([3,4,2,5][usize::from(*facing)]),
                Some(Decoration::Frame{facing,..})=>Some(usize::from(*facing)),
                _=>None,
            };
            out.actors.push((a.pos,face));
        }
    }
    if let Some(old)=previous.filter(|v|v.faces==faces && v.shapes==out.shapes && v.pose.span==pose.span) {
        out.grid=old.grid;
        out.slice=old.slice;
        out.outline.reuse_membership(old.outline);
    }
    out
}

const CONFLICT_LIMIT:usize=96;
const CONFLICT_LINES:usize=24;

#[derive(Default)]
struct Conflicts {
    nearest:std::collections::BinaryHeap<(u64,Pos)>,
    hidden:usize,
}
impl Conflicts {
    fn mark(&mut self,pos:Pos,dist_sq:f64) {
        // Non-negative squared distances have the same bit and numeric order.
        let key=(dist_sq.to_bits(),pos);
        if self.nearest.len()<CONFLICT_LIMIT {
            self.nearest.push(key);
        } else {
            self.hidden+=1;
            if let Some(mut far)=self.nearest.peek_mut() {
                if key<*far {*far=key;}
            }
        }
    }
    fn draw(&self,lines:&mut Vec<WorldLine>) {
        for &(_,pos) in &self.nearest {guide_conflict(pos,lines);}
    }
    fn limit(&mut self,lines:usize) {
        while self.nearest.len()>lines/CONFLICT_LINES {
            self.nearest.pop();
            self.hidden+=1;
        }
    }
}

fn conflict_dist(min:V,eye:V,pos:Pos)->f64 {
    let rel:V=std::array::from_fn(|a|min[a]+pos[a] as f64+0.5-eye[a]);
    rel.iter().map(|v|v*v).sum()
}

fn color_for(color:u32,solid:bool,mark:Option<Mark>,opacity:Opacity)->u32 {
    if solid {return color;}
    match mark {
        None=>opacity.color(color,GHOST>>24),
        Some(Mark::Unknown)=>opacity.color(color,GUIDE_UNKNOWN_ALPHA),
        Some(Mark::Missing)=>opacity.color(color,GUIDE_MISSING_ALPHA),
        Some(_)=>(color&0x00ff_ffff)|(GUIDE_WRONG_ALPHA<<24),
    }
}

fn origin(pos:Pos,min:V,eye:V,mark:Option<Mark>,conflicts:Option<&mut Conflicts>)->V {
    let world=std::array::from_fn(|a|min[a]+f64::from(pos[a]));
    if mark.is_some_and(Mark::conflict) && let Some(c)=conflicts {
        c.mark(world.map(|v|v as i32),conflict_dist(min,eye,pos));
    }
    towards_camera(world,eye,GHOST_LAYER)
}

#[derive(Default)]
pub struct Scratch {
    picks:Vec<(Pos,usize,u8)>,
    demo:Vec<ModelInstance>,
    lines:Vec<WorldLine>, quads:Vec<WorldQuad>,
    ribbons:Vec<WorldQuad>,
}

// If the line pool fills, use the remaining WorldQuad pool for camera-facing
// strips. Project the perpendicular in pixels, then scale each end by its own
// depth so distant runs have the same width as nearby ones.
#[derive(Clone,Copy)]
pub struct StrokeView {
    axes:[V;3],
    scale:[f64;2],
    translation:V,
}
impl StrokeView {
    pub fn new(view:&[f32;16],projection:&[f32;16],[w,h]:[u32;2])->Option<Self> {
        let scale=[f64::from(w)*f64::from(projection[0]),f64::from(h)*f64::from(projection[5])];
        if !scale.iter().all(|s|s.is_finite() && s.abs()>1e-6) || !view.iter().chain(projection).all(|v|v.is_finite())
            || (projection[11]+1.).abs()>1e-5 || projection[15]!=0. {return None;}
        let axes=std::array::from_fn(|i|std::array::from_fn(|j|f64::from(view[4*j+i])));
        Some(Self{axes,scale,translation:std::array::from_fn(|i|f64::from(view[12+i]))})
    }
    fn ribbon(self,line:&WorldLine,eye:V)->Option<WorldQuad> {
        use crate::scene::{dot,minus};
        let [right,up,back]=self.axes;
        let [sx,sy]=self.scale;
        // Horizon's line shader shrinks camera-relative coordinates by 1/256.
        let [mut a,mut b]=[line.from,line.to].map(|p|minus(p,eye).map(|v|v*(255./256.)));
        let [x,y,z]=self.translation;
        let (mut da,mut db)=(-dot(back,a)-z,-dot(back,b)-z);
        const NEAR:f64=0.05;
        if da<NEAR && db<NEAR {return None;}
        if da<NEAR || db<NEAR {
            let t=(NEAR-da)/(db-da);
            let cut=std::array::from_fn(|i|a[i]+t*(b[i]-a[i]));
            if da<NEAR {a=cut;da=NEAR;}else{b=cut;db=NEAR;}
        }
        let dx=sx*((dot(right,b)+x)/db-(dot(right,a)+x)/da);
        let dy=sy*((dot(up,b)+y)/db-(dot(up,a)+y)/da);
        let len=(dx*dx+dy*dy).sqrt();
        if len<1e-9 || !len.is_finite(){return None;}
        let offset=|p:V,z:f64|std::array::from_fn(|i|eye[i]+p[i]+
            z*f64::from(line.width)/len*(up[i]*dx/sy-right[i]*dy/sx));
        Some(WorldQuad::new([offset(a,-da),offset(a,da),offset(b,db),offset(b,-db)],line.color,line.depth))
    }
}

fn edge_budget(usage:mod_api::WorldDrawUsage,lines:usize,quads:usize,handles:bool)->(usize,usize) {
    // X/Y/Z each need a glyph and its background.
    let labels=if handles {AXES.len()*2}else{0};
    ((usage.line_capacity.saturating_sub(usage.lines) as usize).saturating_sub(lines),
     (usage.quad_capacity.saturating_sub(usage.quads) as usize).saturating_sub(quads+labels))
}

fn blueprint(draw:&mut dyn WorldDrawContext,view:&mut Prepared,clip:&Blueprint,camera:Camera,r:&mut Report,
             scratch:&mut Scratch,guide:Option<&View>,opacity:Opacity,hidden:&[u64],display:Display) {
    if view.error.is_some(){r.incompatible=true;return;}
    let usage=draw.usage();
    stage_frame(view,clip,camera,r,&mut scratch.picks,guide,opacity,usage,hidden);
    if display==Display::Hologram {view.frame.conflicts.draw(&mut scratch.lines);}
    else {r.conflicts_hidden=0;}
    // Even identical frames must be submitted again: Horizon owns the
    // transient draw list and resets it for each view.
    for &i in &view.frame.active {
        let batch=&view.frame.batches[i];
        if draw.draw_model_instances(view.models[i],batch).is_err(){r.incompatible=true;}
        else {r.batches+=1;r.instances+=batch.len();}
    }
}

fn stage_frame(view:&mut Prepared,clip:&Blueprint,camera:Camera,r:&mut Report,
               picks:&mut Vec<(Pos,usize,u8)>,guide:Option<&View>,opacity:Opacity,usage:mod_api::WorldDrawUsage,hidden:&[u64]) {
    let remaining=usage.instances_capacity.saturating_sub(usage.instances_used) as usize;
    let layer=guide.and_then(|g|g.layer).filter(|_|clip.span[1]>1);
    let lines=(usage.line_capacity.saturating_sub(usage.lines) as usize)
        .saturating_sub(if guide.is_some(){12}else{0});
    let placing=!hidden.is_empty();
    let tint_revision=if camera.solid {0}else{guide.map_or(0,|g|g.tint_revision)};
    let key=FrameKey{camera,layer,remaining,lines,opacity,placing,errors_only:view.errors_only,tint_revision};
    let frame=&mut view.frame;
    if let Some((old,report))=frame.last && old==key {*r=report;return;}
    frame.reset();
    let geo=Geometry{clip,shapes:&view.shapes,guide,hidden,faces:view.faces};
    picks.clear();
    let stats=if view.errors_only {
        // Share the filtered outline membership. A hidden pending neighbour
        // must not punch a hole in a visible error model.
        view.outline.errors(clip.span).visit_visible(&geo,view.map,camera,remaining,layer,
            |p,i,_|{picks.push((p,i,0));true})
    }else{
        let slot=if layer.is_some(){&mut view.slice}else{&mut view.grid};
        if slot.as_ref().is_some_and(|grid|grid.layer()!=layer){*slot=None;}
        let grid=slot.get_or_insert_with(||Grid::new(clip.span,layer,SIDE));
        grid.visit(&geo,view.map,camera,remaining,|p,i,mask|picks.push((p,i,mask)))
    };
    r.pending=stats.pending;
    r.excluded=stats.outside+stats.back;
    r.culled_sections=stats.culled;
    r.interior=stats.interior;
    r.copies=stats.interior;
    r.sampled=stats.sampled;
    if remaining==0 && stats.sampled>0 {r.incompatible=true;return;}
    let mut spare=remaining-picks.len();
    for &(pos,i,mask) in picks.iter(){
        let style=&view.styles[usize::from(clip.data[i])-1];
        let mark=guide.map(|g|g.marks[i]);
        let at=origin(pos,camera.min,camera.eye,mark,Some(&mut frame.conflicts));
        // Keep the solid visibility tests while blending pending surfaces.
        let color=color_for(style.primary.model.color,camera.solid && !placing,mark,opacity);
        frame.push(&style.primary,at,mask,color,r);
        r.approximate+=usize::from(style.approximate || style.details.len()>spare);
        if style.details.len()<=spare {
            spare-=style.details.len();
            for part in &style.details {frame.push(part,at,mask,color,r);}
        }
    }
    frame.conflicts.limit(lines);
    r.conflicts_hidden=frame.conflicts.hidden;
    r.copies+=picks.len();
    // Bound high-water storage after visiting many disjoint material sets.
    if frame.reserved>usage.instances_capacity as usize*3 {
        frame.reserved=0;
        for batch in &mut frame.batches {
            batch.shrink_to_fit();
            frame.reserved+=batch.capacity();
        }
    }
    if stats.pending==0 {frame.last=Some((key,*r));}
}

fn borders(scene:&Scene, lines:&mut Vec<WorldLine>) {
    // Emit each edge once, with short light ticks on the corners.
    for i in 0..8 {
        for axis in 0..3 {
            if i&(1<<axis)!=0 {continue;}
            let p=scene.corner(i);
            let q=scene.corner(i|(1<<axis));
            lines.push(WorldLine::new(shift(p,axis,0.22),shift(q,axis,-0.22),PURPLE,2.2,DEPTH));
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

fn arrow_base(center:V,axis:usize,r:f64)->[V;4] {
    [(-r,-r),(r,-r),(r,r),(-r,r)].map(|(a,b)|
        shift(shift(center,(axis+1)%3,a),(axis+2)%3,b))
}

fn arrows(scene:&Scene,lines:&mut Vec<WorldLine>,quads:&mut Vec<WorldQuad>) {
    let origin=scene.pivot();
    let scale=scene.handle_scale;
    for axis in 0..3 {
        let selected=scene.axis()==Some(axis);
        let color=if selected {0xffffdb63} else {AXIS_COLORS[axis]};
        let neck=shift(origin,axis,(TIP-0.42)*scale);
        let tip=shift(origin,axis,TIP*scale);
        lines.push(WorldLine::new(origin,neck,color,if selected{6.0}else{4.0},HANDLES));
        let base=arrow_base(neck,axis,scale*if selected {0.17}else{0.13});
        let end=arrow_base(tip,axis,0.009*scale);
        quads.push(WorldQuad::new(base,color,HANDLES));
        for a in 0..4 {
            let b=(a+1)%4;
            quads.push(WorldQuad::new([base[a],base[b],end[b],end[a]],color,HANDLES));
        }
    }
}

const HIGHLIGHT:u32=0xffffd56a;
fn rings(scene:&Scene,only:Option<usize>,lines:&mut Vec<WorldLine>) {
    let pivot=scene.handle_pivot();
    let radius=RADIUS*scene.handle_scale;
    let focus=scene.axis();
    // Draw the selected axis last at intersections. Endpoints are shared
    // and each ring is a single closed sequence of line segments.
    for active in [false,true] {
        for axis in 0..3 {
            if only.is_some_and(|a|a!=axis) || active!=(focus==Some(axis)) {continue;}
            let color=if active {HIGHLIGHT} else {AXIS_COLORS[axis]};
            let width=if active {5.0} else {3.0};
            let mut start=gizmo::vertex(pivot,axis,0,radius);
            for k in 1..=SEGMENTS {
                let end=gizmo::vertex(pivot,axis,k,radius);
                let front=match scene.spin {
                    Some(_) if !active=>0x50000000|(color&0x00ffffff),
                    _=>color,
                };
                lines.push(WorldLine::new(start,end,front,width,HANDLES));
                start=end;
            }
            for q in 0..4 {
                let angle=f64::from(q)*std::f64::consts::FRAC_PI_2;
                let a=gizmo::point(pivot,axis,angle,radius-0.11*scene.handle_scale);
                let b=gizmo::point(pivot,axis,angle,radius+0.11*scene.handle_scale);
                lines.push(WorldLine::new(a,b,color,width,HANDLES));
            }
        }
    }
    if let Some(s)=scene.spin {
        let start=gizmo::point(pivot,s.hit.axis,s.hit.angle,radius);
        let cursor=gizmo::point(pivot,s.hit.axis,s.angle,radius);
        lines.push(WorldLine::new(pivot,start,0xaaffffff,2.,HANDLES));
        if s.moved {lines.push(WorldLine::new(pivot,cursor,HIGHLIGHT,3.,HANDLES));}
    }
}

fn obstruction(pos:Pos, lines:&mut Vec<WorldLine>) {
    outline(pos,0xffff4958,lines);
}
fn outline(pos:Pos,color:u32,lines:&mut Vec<WorldLine>) {
    let p=pos.map(|n|f64::from(n)-0.007);
    let corner=|mask:usize| std::array::from_fn(|i|
        if mask&(1<<i)==0 {p[i]} else {p[i]+1.014});
    for m in 0..8 {
        for a in 0..3 {
            if m&(1<<a)==0 {
                lines.push(WorldLine::new(corner(m),corner(m|(1<<a)),color,4.2,DEPTH));
            }
        }
    }
}

// Small corner brackets preserve material readability instead of drawing
// a continuous red grid over every conflicting block. They stay anchored
// to the actual target, even when a slab or carpet is hidden inside terrain.
fn guide_conflict(pos:Pos,lines:&mut Vec<WorldLine>) {
    let p=pos.map(|n|f64::from(n)-0.008);
    for mask in 0..8 {
        let corner:V=std::array::from_fn(|i|p[i]+if mask&(1<<i)==0 {0.}else{1.016});
        for axis in 0..3 {
            let delta=if mask&(1<<axis)==0 {0.16}else{-0.16};
            lines.push(WorldLine::new(corner,shift(corner,axis,delta),CONFLICT_COLOR,1.8,DEPTH));
        }
    }
}

fn entity_marker(p:V,face:Option<usize>,lines:&mut Vec<WorldLine>) {
    let mut stroke=|a,b|lines.push(WorldLine::new(a,b,0xffffcd68,2.4,DEPTH));
    if let Some(face)=face {
        let normal=[1,1,2,2,0,0][face];
        let corners=arrow_base(p,normal,0.39);
        for i in 0..4 {stroke(corners[i],corners[(i+1)%4]);}
        stroke(p,shift(p,normal,if face%2==0 {-0.32}else{0.32}));
    }else{
        for axis in 0..3 {
            let (a,b)=if axis==1 {(0.,0.85)}else{(-0.22,0.22)};
            stroke(shift(p,axis,a),shift(p,axis,b));
        }
    }
}

pub fn draw_scene(draw:&mut dyn WorldDrawContext, scene:&Scene, mode:Mode, palette:Palette, blocked:Option<Pos>,
                  eye:V,frustum:Option<Frustum>,stroke:Option<StrokeView>,mut view:Option<(&mut Prepared,&Blueprint)>, scratch:&mut Scratch,
                  guide:Option<&View>,settings:Settings,hidden:&[u64],survival:bool,target:Option<usize>)->Report {
    let mut report=Report::default();
    scratch.lines.clear();
    scratch.quads.clear();
    let placing=!hidden.is_empty();
    let display=if placing || view.is_none() {Display::Hologram}else{settings.outline.mode(survival)};
    let solid=!placing && settings.solid_for(mode,guide.is_some());
    if mode.models() && display.models() {
        if let Some((v,clip))=view.as_mut() {
            let camera=Camera{eye,min:scene.min,frustum,solid:solid || placing};
            v.errors_only=display==Display::Combined && settings.outline.errors && guide.is_some();
            blueprint(draw,v,clip,camera,&mut report,scratch,guide,settings.opacity,hidden,display);
        }else {arch(draw,scene,palette,solid,eye,&mut report,settings,&mut scratch.demo);}
    }
    let (lines,quads)=(&mut scratch.lines,&mut scratch.quads);
    if display.models() && let Some((view,_))=view.as_ref() {
        for &(point,face) in &view.actors {
            let p:V=std::array::from_fn(|i|scene.min[i]+point[i]);
            entity_marker(p,face,lines);
        }
    }
    if display.models() {
        if mode.faces() && (mode==Mode::Faces || !solid) { surfaces(scene,quads); }
        if mode.edges() { borders(scene,lines); }
    }
    offset_selection(lines,quads,eye);
    if let Some(pos)=blocked {obstruction(pos,lines);}
    if display==Display::Hologram && let Some(g)=guide {
        if let Some(i)=g.selected {
            let local=crate::blueprint::local(g.clip.span,i);
            let start=lines.len();
            outline(std::array::from_fn(|a|scene.min[a] as i32+local[a]),0xffffcd68,lines);
            // The explicitly selected error must remain locatable even
            // behind a wall of solid preview blocks.
            if solid {for line in &mut lines[start..] {line.depth=HANDLES;}}
        }
    }
    let handles=mode.axes() && scene.handle_scale>0.;
    if handles {
        if let Mode::Rings(only)=mode {rings(scene,only,lines);}
        else {arrows(scene,lines,quads);}
    }
    // Reserve both foreground pools first; submit the controls last.
    if view.as_ref().is_some_and(|(v,_)|v.error.is_some()){report.incompatible=true;}
    if display.outlines() && !report.incompatible && let Some((v,clip))=view {
        let (native,extra)=edge_budget(draw.usage(),lines.len(),quads.len(),handles);
        let free=native+if stroke.is_some(){extra}else{0};
        let camera=Camera{eye,min:scene.min,frustum,solid:false};
        let (edges,stats)=v.outline.stage(clip,v.map,camera,guide,settings.outline,target,free);
        if display==Display::Outline {
            report.copies=stats.submitted;
            report.sampled=stats.sampled;
            report.excluded=stats.outside;
            report.culled_sections=stats.culled;
            report.pending=stats.pending;
        }
        let (edges,overflow)=edges.split_at(native.min(edges.len()));
        if !overflow.is_empty() && let Some(projection)=stroke {
            scratch.ribbons.clear();
            scratch.ribbons.extend(overflow.iter().filter_map(|line|projection.ribbon(line,eye)));
            if !scratch.ribbons.is_empty() {
                if draw.quads(&scratch.ribbons).is_ok(){report.quads=scratch.ribbons.len();}
                else {report.faces_error=true;report.outlines_partial=true;}
            }
        }
        if !edges.is_empty() {
            if draw.lines(edges).is_ok(){report.lines=edges.len();}
            else{report.lines_error=true;report.outlines_partial=true;}
        }
        report.outlines_partial|=v.outline.partial || stats.sampled>0 || stats.pending>0;
    }
    if !quads.is_empty() {
        if draw.quads(quads).is_ok() {report.quads+=quads.len();}
        else {report.faces_error=true;}
    }
    if !lines.is_empty() {
        // A shared budget can shrink after another mod draws. Preserve the
        // controls (appended last), even if decoration lines have to go.
        let usage=draw.usage();
        let free=usage.line_capacity.saturating_sub(usage.lines) as usize;
        if lines.len()>free {
            lines.drain(..lines.len()-free);
            report.lines_error=true;
        }
        if draw.lines(lines).is_ok() {report.lines+=lines.len();}
        else {report.lines_error=true;}
    }
    if handles {
        for axis in 0..3 {
            let color=if scene.axis()==Some(axis) {HIGHLIGHT} else {AXIS_COLORS[axis]};
            let label=if let Mode::Rings(only)=mode {
                if only.is_some_and(|a|a!=axis) {continue;}
                gizmo::point(scene.handle_pivot(),axis,std::f64::consts::FRAC_PI_4,(RADIUS+0.27)*scene.handle_scale)
            } else {shift(scene.pivot(),axis,(TIP+0.23)*scene.handle_scale)};
            let text=WorldText::new(label,AXES[axis],color,HANDLES)
                .scale((1.3*scene.handle_scale) as f32).background();
            report.text_error|=draw.text(&text).is_err();
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    // Drive the same template, mark and depth logic as the model batcher
    // with standalone instances, without constructing opaque SDK handles.
    fn stage(batch:&mut Vec<ModelInstance>,local:&[ModelInstance],min:V,eye:V,solid:bool,
             guide:Option<&View>,mut conflicts:Option<&mut Conflicts>,opacity:Opacity) {
        let map=Mapping::new(crate::scene::Pose::new([0;3],0,false).unwrap(),false);
        batch.clear();
        let Some(first)=local.first() else {return;};
        let part=Part::new(0,*first,0,map);
        for &copy in local {
            let pos=copy.origin.map(|n|n as i32);
            let mark=guide.map(|g|g.mark(pos));
            if matches!(mark,Some(Mark::Done|Mark::Outside)){continue;}
            let at=origin(pos,min,eye,mark,conflicts.as_deref_mut());
            batch.push(part.instance(at,0,color_for(copy.color,solid,mark,opacity)));
        }
    }
    use crate::scene::Ray;
    fn fixture()->Scene {
        Scene::in_front(Ray::new([0.,65.,0.],[0.,0.,-1.]).unwrap())
    }

    // Run the production frame builder without forging SDK model handles.
    fn staged_stone(clip:&Blueprint,pinned:bool)->Prepared {
        let pose=crate::scene::Pose::new([0;3],0,false).unwrap().with_span(clip.span);
        let mut view=Prepared::new(pose,pinned,true);
        let primary=Part::new(0,ModelInstance::at([0.;3],u32::MAX),0,view.map);
        view.styles.push(Style{primary,details:vec![],approximate:false});
        view.shapes.push(Shape::Full);
        view.frame.batches.push(vec![]);
        view
    }
    fn frame(view:&mut Prepared,clip:&Blueprint,guide:Option<&View>,camera:Camera,available:u32)->Report {
        let mut r=Report::default();
        stage_frame(view,clip,camera,&mut r,&mut vec![],guide,Opacity::default(),
            mod_api::WorldDrawUsage::new(0,4096,0,4096,16384-available,16384),&[]);
        r
    }

    #[test]
    fn active_camera_centre_picks_scaled_ring_off_axis_in_all_three_views(){
        let mut scene=fixture();
        let pose=scene.pose();
        let pivot=scene.pivot();
        for (distance,sign) in [(12.,1.),(16.,1.),(8.,-1.)] {
            for size in [60,100,140] {
                let mut projection=[0.;16];
                projection[5]=1.5;
                let mut view=[0.;16];
                view[10]=sign as f32;
                // The reticle looks along +/-Z at a point on the X edge,
                // not at the pivot. Changing F5 may reverse the ray entirely.
                let radius=distance*0.36*f64::from(size)/150.;
                let eye=shift(shift(pivot,0,radius),2,sign*distance);
                scene.project_handles(eye,&view,&projection,size);
                scene.track_rings(Ray::from_view(eye,&view).unwrap(),Some(2));
                assert_eq!(scene.axis(),Some(2));
                assert!((scene.handle_scale*RADIUS-radius).abs()<1e-8);
                scene.release();
                assert_eq!(scene.pose(),pose);
                assert_eq!(scene.pivot(),pivot);
            }
        }
    }

    #[test]
    fn projected_controls_match_hit_regions_and_preserve_world_units(){
        for (distance,sign) in [(2.,1.),(9.,1.),(13.,1.),(13.,-1.),(256.,-1.),(512.,1.)] {
            for degrees in [35f32,70.,105.] {
                let focal=1./(degrees.to_radians()*0.5).tan();
                let mut projection=[0.;16];
                projection[5]=focal;
                let mut matrix=[0.;16];
                matrix[10]=sign as f32;
                let mut scene=fixture();
                let pose=scene.pose().unwrap();
                let pivot=scene.pivot();
                let eye=shift(pivot,2,sign*distance);
                scene.project_handles(eye,&matrix,&projection,100);
                let scale=scene.handle_scale;
                let mut lines=vec![];
                let mut quads=vec![];
                arrows(&scene,&mut lines,&mut quads);
                let projected=|p:V|(p[0]-pivot[0]).hypot(p[1]-pivot[1])*f64::from(focal)/distance;
                assert!((projected(quads[1].corners[2])-0.30).abs()<0.001);
                assert_eq!(lines[0].width,4.);
                lines.clear();
                rings(&scene,Some(2),&mut lines);
                assert!(lines[..SEGMENTS].iter().all(|l|(projected(l.from)-0.36).abs()<1e-6
                    && l.width==3. && l.depth==HANDLES));
                let aim=|p|Ray::new(eye,crate::scene::minus(p,eye)).unwrap();
                scene.track_rings(aim(shift(pivot,0,(RADIUS+0.3)*scale)),Some(2));
                assert!(!scene.press());
                scene.track_rings(aim(lines[9].from),Some(2));
                assert!(scene.press());
                scene.track_rings(aim(lines[9+SEGMENTS/4].from),Some(2));
                scene.finish();
                assert_eq!(scene.pose(),Some(pose.rotated(2,1)));
                let mut scene=Scene::from_pose(pose);
                scene.project_handles(eye,&matrix,&projection,100);
                let target=shift(pivot,0,TIP*scale);
                scene.track(aim(shift(target,1,0.4*scale)));
                assert!(!scene.press());
                scene.track(aim(target));
                assert!(scene.press());
                scene.track(aim(shift(target,0,1.)));
                scene.finish();
                assert_eq!(scene.min,shift(pose.min.map(f64::from),0,1.));
                scene.project_handles(shift(pivot,2,-sign*distance),&matrix,&projection,100);
                assert_eq!(scene.handle_scale,0.);
                assert!(!scene.press());
            }
        }
    }

    #[test]
    fn pending_hologram_reuses_sections_exposes_new_faces_and_restores_the_preview(){
        use crate::{lang::Language,progress::{Build,Counts,Stage}};
        let clip=Blueprint::new([24;3],vec!["minecraft:stone".into()],vec![1;24*24*24]).unwrap();
        let mut view=staged_stone(&clip,false);
        let cam=Camera{eye:[12.,-40.,12.],min:[0.;3],solid:true,frustum:None};
        let before=frame(&mut view,&clip,None,cam,16384);
        assert_eq!(before.accounted(),clip.count);
        let mut build=Build::new(clip.data.len(),clip.count,Language::Spanish).unwrap();
        let mut picks=vec![];
        let mut done=0;
        for layer in 0..=24 {
            if layer>0 {
                let end=layer*576;
                let counts=Counts{stage:Stage::Write,done:end,total:clip.count};
                let indices=(done as u32..end as u32).collect::<Vec<_>>();
                assert!(build.receive(&counts.encode(layer as u32,&indices),&clip,Language::Spanish));
                view.retire(&clip,&build.hidden,&build.changed);
                done=end;
            }
            let mut r=Report::default();
            stage_frame(&mut view,&clip,cam,&mut r,&mut picks,None,Opacity::default(),
                mod_api::WorldDrawUsage::new(0,4096,0,4096,0,16384),&build.hidden);
            assert_eq!(r.pending,0);
            assert_eq!(r.accounted(),clip.count-done);
            assert_eq!(picks.len(),if layer==24 {0}else{576});
            assert!(picks.iter().all(|(p,i,mask)|p[1]==layer as i32 && *i>=done && *mask==62));
            assert!(view.frame.batches[0].iter().all(|m|m.color==GHOST && m.hidden_faces==62));
        }
        assert!(view.frame.active.is_empty());
        view.restore_preview();
        let restored=frame(&mut view,&clip,None,cam,16384);
        assert_eq!(restored.accounted(),clip.count);
        assert_eq!(restored.masked,before.masked);
        assert!(view.frame.batches[0].iter().all(|m|m.color==u32::MAX));
    }

    #[test]
    fn stationary_batches_follow_capacity_camera_mode_and_face_toggles(){
        let clip=Blueprint::new([24;3],vec!["minecraft:stone".into()],vec![1;24*24*24]).unwrap();
        let mut view=staged_stone(&clip,false);
        let mut camera=Camera{eye:[12.,12.,55.],min:[0.;3],solid:true,frustum:None};
        let solid=frame(&mut view,&clip,None,camera,16384);
        assert_eq!((solid.accounted(),solid.masked),(clip.count,5*576));
        assert_eq!(view.frame.active,[0]);
        assert_eq!(view.frame.batches[0].len(),576);
        assert!(view.frame.batches[0].iter().all(|m|m.hidden_faces==55 && m.color==u32::MAX));
        // An identical view does not even enumerate the cells again.
        let mut r=Report::default();
        let mut picks=vec![];
        stage_frame(&mut view,&clip,camera,&mut r,&mut picks,None,Opacity::default(),
            mod_api::WorldDrawUsage::new(0,4096,0,4096,0,16384),&[]);
        assert!(picks.is_empty());
        assert_eq!(r.masked,solid.masked);
        camera.eye[2]=-30.;
        let partial=frame(&mut view,&clip,None,camera,300);
        assert_eq!(partial.accounted(),clip.count);
        assert_eq!(view.frame.batches[0].len(),300);
        assert!(view.frame.batches[0].iter().all(|m|m.hidden_faces==59));
        assert!(frame(&mut view,&clip,None,camera,0).incompatible);
        assert!(view.frame.active.is_empty());
        camera.solid=false;
        let ghost=frame(&mut view,&clip,None,camera,16384);
        assert_eq!(ghost.interior,22*22*22);
        assert_eq!(view.frame.batches[0].len(),3176);
        assert!(view.frame.batches[0].iter().all(|m|m.color==GHOST));
        view.set_faces(false);
        assert_eq!(frame(&mut view,&clip,None,camera,16384).masked,0);
        assert_eq!(view.frame.batches[0].len(),clip.count);
    }

    #[test]
    fn guide_frame_tracks_changes_in_both_caches_and_non_geometric_alpha_updates(){
        let clip=std::sync::Arc::new(Blueprint::new([3;3],vec!["minecraft:stone".into()],vec![1;27]).unwrap());
        let mut guide=crate::survival::Guide::new(clip.clone(),[0;3],(0,256)).unwrap();
        let mut view=staged_stone(&clip,true);
        let mut cam=Camera{eye:[1.5,1.5,8.],min:[0.;3],solid:true,frustum:None};
        for layer in [None,Some(1)] {
            guide.restore_layer(layer);
            frame(&mut view,&clip,Some(&guide.view),cam,16384);
            let batch=&view.frame.batches[0];
            assert_eq!(batch.len(),9);
            // The eye straddles the slice: both caps must survive. The
            // unsliced cube instead exposes just its nine front faces.
            if layer.is_some(){assert!(batch.iter().all(|m|m.hidden_faces&3==0));}
            else {assert!(batch.iter().all(|m|m.hidden_faces==55));}
        }
        guide.scan(|p,_|if p==[1,1,2]{Mark::Done}else{Mark::Missing});
        view.patch(&guide.view,&guide.changed);
        for layer in [Some(1),None] {
            guide.restore_layer(layer);
            frame(&mut view,&clip,Some(&guide.view),cam,16384);
            let exposed=towards_camera([1.;3],cam.eye,GHOST_LAYER);
            assert!(view.frame.batches[0].iter().any(|m|m.origin==exposed));
        }
        cam.solid=false;
        for (mark,alpha) in [(Mark::Unknown,GUIDE_UNKNOWN_ALPHA),(Mark::Missing,GUIDE_MISSING_ALPHA)] {
            guide.scan(|_,_|mark);
            view.patch(&guide.view,&guide.changed);
            frame(&mut view,&clip,Some(&guide.view),cam,16384);
            assert_eq!(view.frame.batches[0].len(),26);
            assert!(view.frame.batches[0].iter().all(|m|m.color>>24==alpha));
        }
    }

    #[test]
    fn repeated_import_clear_and_world_unload_release_the_frame_and_clip(){
        use std::sync::Arc;
        let source=Blueprint::new([32;3],vec!["minecraft:stone".into()],vec![1;32768]).unwrap();
        let bytes=crate::format::encode(&source,4000).unwrap();
        let lab=crate::FinterLab::default();
        let cam=Camera{eye:[16.,16.,64.],min:[0.;3],solid:true,frustum:None};
        for iteration in 0..8 {
            let clip=Arc::new(crate::format::decode(&bytes,false).unwrap());
            let weak=Arc::downgrade(&clip);
            let mut view=staged_stone(&clip,false);
            let mut scratch=Scratch::default();
            let mut report=Report::default();
            stage_frame(&mut view,&clip,cam,&mut report,&mut scratch.picks,None,Opacity::default(),
                mod_api::WorldDrawUsage::new(0,4096,0,4096,0,16384),&[]);
            assert_eq!(report.accounted(),32768);
            assert!(view.frame.reserved>0 && scratch.picks.capacity()>0);
            lab.show_clip(clip,"stone.schem".into());
            let mut state=lab.state();
            state.preview=Some(view);
            state.scratch=scratch;
            state.settings_loaded=true;
            if iteration%2==0 {
                state.clear();
                assert!(weak.upgrade().is_some()); // /flab paste remains available
                assert!(state.preview.is_none() && state.scratch.picks.capacity()==0);
            }
            state.leave_world();
            assert!(state.preview.is_none() && state.scratch.picks.capacity()==0);
            assert!(!state.settings_loaded && weak.upgrade().is_none());
        }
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
    fn local_hidden_faces_follow_the_final_transform() {
        let map=|[a,b,c]:[f32;3],t:&[f32;12]|-> [f32;3] {
            std::array::from_fn(|i| {
                let m=&t[4*i..];
                a*m[0]+b*m[1]+c*m[2]
            })
        };
        // Every orientation used by the preview hides the same world side
        // after transforming the local face normal: logs, top stairs,
        // trapdoors and multipart sides.
        for along_x in [true,false] {
            let mut log=ModelInstance::at([0.;3],0xffffffff);
            horizontal(&mut log,along_x);
            let faces=if along_x {[4,5,2,3,1,0]} else {[2,3,1,0,4,5]};
            for (local,&expected) in faces.iter().enumerate() {
                assert_eq!(world_face(&log.transform,local),expected);
                assert_eq!(local_hidden(1<<expected,&log.transform),1<<local);
                assert_eq!(map(FACE_NORMAL[local],&log.transform),FACE_NORMAL[expected].map(f32::from));
            }
            assert_eq!(log.hidden_faces,0);
        }
        for name in ["minecraft:oak_stairs[facing=north,half=top,shape=straight]",
                     "minecraft:oak_stairs[facing=east,half=bottom,shape=outer_left]",
                     "minecraft:oak_trapdoor[facing=south,half=top,open=true]",
                     "minecraft:spruce_trapdoor[facing=west,half=bottom,open=false]"] {
            for turn in 0..4 {
                let mut copy=ModelInstance::at([0.;3],0xffffffff);
                orient_model(&mut copy,name);
                rotate_y(&mut copy,turn);
                for world in 0..6 {
                    let local=local_hidden(1<<world,&copy.transform);
                    assert_eq!(local.count_ones(),1,"{name} turn {turn} world {world}");
                    assert_eq!(map(FACE_NORMAL[local.trailing_zeros() as usize],&copy.transform),
                               FACE_NORMAL[world].map(f32::from));
                }
            }
        }
        let mut copy=ModelInstance::at([0.;3],0xffffffff);
        assert_eq!(local_hidden(0b11_1111,&copy.transform),0b11_1111);
        offset_model(&mut copy,[12.,70.,6.]);
        assert_eq!(local_hidden(0b101010,&copy.transform),0b101010);
    }

    #[test]
    fn blocked_cell_is_one_red_outline() {
        let mut lines=Vec::new();
        obstruction([25,-60,8],&mut lines);
        assert_eq!(lines.len(),12);
        assert!(lines.iter().all(|l|l.color==0xffff4958 && l.from!=l.to));
    }

    fn vertex_of(copy:&ModelInstance,v:V)->V {
        std::array::from_fn(|i| {
            let m=&copy.transform[4*i..];
            copy.origin[i]+f64::from(m[3])+(0..3).map(|j|v[j]*f64::from(m[j])).sum::<f64>()
        })
    }

    #[test]
    fn ghost_face_edge_and_real_block_do_not_share_depth_or_change_projection() {
        let s=fixture();
        let p=s.min;
        for eye in [[12.,70.,6.],[-30.,20.,-33.],[0.125,65.01,50.]] {
            let mut model=ModelInstance::at(p,0xffffffff);
            offset_model(&mut model,eye);
            let mut lines=vec![WorldLine::new(p,shift(p,0,1.),PURPLE,1.,DEPTH)];
            let mut faces=vec![];
            surfaces(&s,&mut faces);
            offset_selection(&mut lines,&mut faces,eye);
            let layers=[p,model.origin,faces[0].corners[0],lines[0].from];
            for pair in layers.windows(2) {
                let near=crate::scene::minus(pair[1],eye);
                let far=crate::scene::minus(pair[0],eye);
                assert!(crate::scene::dot(near,near)<crate::scene::dot(far,far));
                for i in 0..2 {assert!((near[i]/near[2]-far[i]/far[2]).abs()<1e-10);}
            }
        }
    }

    #[test]
    fn camera_bias_preserves_shared_vertices_even_for_rotated_logs() {
        let eye=[25.5,-58.375,8.25];
        for origin in [[25.,-60.,7.],[12_000_000.,-60.,-11_000_000.]] {
            for axis in 0..3 {
                let mut copy=ModelInstance::at(origin,0xffffffff);
                if axis!=1 {horizontal(&mut copy,axis==0);}
                let mut neighbor=ModelInstance::at(shift(origin,axis,1.),0xffffffff);
                offset_model(&mut copy,eye);
                offset_model(&mut neighbor,eye);
                for u in [0.,1.] {for v in [0.,1.] {
                    let local=[u,1.,v];
                    let other=match axis {0=>[0.,1.-u,v],1=>[u,0.,v],_=>[u,1.-v,0.]};
                    assert_eq!(vertex_of(&copy,local),vertex_of(&neighbor,other));
                }}
            }
        }
    }

    #[test]
    fn three_coloured_rings_and_single_axis_mode_are_bounded() {
        let mut s=fixture();
        let mut lines=vec![];
        rings(&s,None,&mut lines);
        assert_eq!(lines.len(),3*(SEGMENTS+4));
        for a in 0..3 {
            let group=&lines[a*(SEGMENTS+4)..(a+1)*(SEGMENTS+4)];
            assert_eq!(group[0].from,group[SEGMENTS-1].to);
            assert!(group.iter().all(|l|l.color==AXIS_COLORS[a] && l.from!=l.to));
        }
        lines.clear();
        let p=s.pivot();
        let eye=shift(p,1,9.);
        s.track_rings(Ray::new(eye,[RADIUS,-9.,0.]).unwrap(),Some(1));
        rings(&s,Some(1),&mut lines);
        assert_eq!(lines.len(),SEGMENTS+4);
        assert!(lines.iter().all(|l|l.color==HIGHLIGHT));
    }

    #[test]
    fn preview_culls_only_solid_neighbours_and_recognises_slabs() {
        let clip=crate::blueprint::Blueprint::new([3,1,1],vec!["minecraft:dirt".into(),"minecraft:glass".into()],vec![1,1,2]).unwrap();
        assert_eq!(occluded(&clip,&[true,false],[1,0,0]),1<<4);
        assert_eq!(occluded(&clip,&[true,false],[0,0,0]),1<<5);
        assert_eq!(model_name("minecraft:oak_slab[type=top,waterlogged=false]").unwrap(),"minecraft:block/oak_slab_top");
        assert!(model_name("custom:oak_planks").is_none());
        let models=model_paths();
        assert!(models.contains(&"minecraft:block/oak_door_top_right_open".to_string()));
        for name in ["minecraft:block/gray_carpet","minecraft:block/oak_stairs_inner","minecraft:block/spruce_trapdoor_open","minecraft:block/glass_pane_post"] {assert!(models.iter().any(|s|s==name));}
        assert_eq!(model_name("minecraft:oak_slab[type=double]").unwrap(),"minecraft:block/oak_planks");
        assert_eq!(model_name("minecraft:oak_stairs[shape=outer_left]").unwrap(),"minecraft:block/oak_stairs_outer");
        for id in MODELS {assert!(models.iter().any(|s|s==id));}
    }

    #[test]
    fn doors_and_hanging_markers_track_their_facing() {
        for (turn,dir) in ["east","south","west","north"].iter().enumerate(){
            for (hinge,delta) in [("left",1),("right",3)]{
                let state=format!("minecraft:oak_door[facing={dir},half=upper,hinge={hinge},open=true]");
                assert_eq!(model_name(&state),Some(format!("minecraft:block/oak_door_top_{hinge}_open")));
                let mut door=ModelInstance::at([0.;3],0xffffffff);
                orient_model(&mut door,&state);
                assert_eq!(world_face(&door.transform,5),[5,3,4,2][(turn+delta)%4]);
            }
        }
        for face in 0..6 {
            let mut lines=Vec::new();
            entity_marker([0.;3],Some(face),&mut lines);
            assert_eq!(lines.len(),5);
            let normal=FACE_NORMAL[face].map(f64::from);
            assert_eq!(lines[4].to,normal.map(|x|0.32*x));
            assert!(lines[..4].iter().all(|l|crate::scene::dot(l.from,normal)==0.));
        }
    }

    #[test]
    fn glass_only_hides_faces_against_matching_glass_or_opaque_neighbours(){
        let c=crate::blueprint::Blueprint::new([4,1,1],
            ["minecraft:stone","minecraft:glass","minecraft:red_stained_glass"].map(str::to_owned).to_vec(),
            vec![1,2,2,3]).unwrap();
        assert_eq!(hidden_by_neighbours(&c,&[true,false,false],[1,0,0],Some(2)),0x30);
        assert_eq!(hidden_by_neighbours(&c,&[true,false,false],[2,0,0],Some(2)),0x10);
        assert_eq!(hidden_by_neighbours(&c,&[true,false,false],[3,0,0],Some(3)),0);
    }

    #[test]
    fn dense_9x3x8_preview_never_hides_handles_or_changes_region_depth() {
        let s=Scene::selection([17,-53,-12],[25,-51,-5]);
        assert_eq!(s.size(),[9.,3.,8.]);
        let mut lines=vec![];
        let mut faces=vec![];
        borders(&s,&mut lines);
        surfaces(&s,&mut faces);
        obstruction([18,-52,-10],&mut lines);
        assert!(lines.iter().all(|l|l.depth==WorldDepth::Tested));
        assert!(faces.iter().all(|q|q.depth==WorldDepth::Tested));
        lines.clear();faces.clear();
        arrows(&s,&mut lines,&mut faces);
        assert!(lines.iter().all(|l|l.depth==WorldDepth::ThroughWalls && l.from==s.pivot()));
        assert!(faces.iter().all(|q|q.depth==WorldDepth::ThroughWalls));
        for filter in [None,Some(0),Some(1),Some(2)] {
            lines.clear();
            rings(&s,filter,&mut lines);
            assert!(!lines.is_empty());
            assert!(lines.iter().all(|l|l.depth==WorldDepth::ThroughWalls));
        }
    }

    #[test]
    fn dense_cube_draws_the_shell_and_still_places_all_thousand_blocks() {
        let mut c=crate::blueprint::Blueprint::new([10,10,10],vec!["minecraft:stone".into()],vec![1;1000]).unwrap();
        let interior=|c:&crate::blueprint::Blueprint| (0..c.data.len()).filter(|&i|
            c.data[i]!=0 && occluded(c,&[true],crate::blueprint::local(c.span,i))==0x3f).count();
        assert_eq!(interior(&c),512);
        let pose=crate::scene::Pose::new([100,64,-100],1,true).unwrap();
        assert_eq!(c.cells(pose).count(),1000);
        assert_eq!(occluded(&c,&[false],[3,4,5]),0);
        c.data[crate::blueprint::index(c.span,[3,4,5])]=0;
        assert_eq!(interior(&c),505);
    }

    #[test]
    fn conflict_markers_prioritise_the_nearest_blocks_under_the_shared_cap() {
        let clip=crate::blueprint::Blueprint::new([130,1,1],vec!["minecraft:stone".into()],vec![1;130]).unwrap();
        let mut marks=vec![Mark::Done;130];
        for i in 0..10 {marks[i]=Mark::Wrong;}
        for i in 20..130 {marks[i]=Mark::Wrong;}
        let view=View{clip:std::sync::Arc::new(clip),layer:Some(0),selected:None,tint_revision:0,marks:std::sync::Arc::new(marks)};
        let near=(0..10).map(|x|ModelInstance::at([x as f64,0.,0.],0xffffffff)).collect::<Vec<_>>();
        let far=(20..130).map(|x|ModelInstance::at([x as f64,0.,0.],0xffffffff)).collect::<Vec<_>>();
        let mut lines=vec![];
        let mut conflicts=Conflicts::default();
        for local in [&far,&near] {
            let mut batch=vec![];
            stage(&mut batch,local,[0.;3],[0.5,0.5,0.5],false,Some(&view),Some(&mut conflicts),Opacity::default());
        }
        conflicts.draw(&mut lines);
        assert_eq!(conflicts.nearest.len(),CONFLICT_LIMIT);
        assert_eq!(lines.len(),CONFLICT_LIMIT*CONFLICT_LINES);
        assert_eq!(conflicts.hidden,120-CONFLICT_LIMIT);
        // All 10 nearby conflicts win the budget over distant ones.
        assert_eq!(lines.iter().filter(|l|l.from[0]<15. && l.to[0]<15.).count(),10*CONFLICT_LINES);
        conflicts.limit(2*CONFLICT_LINES+1);
        assert_eq!(conflicts.hidden,118);
        assert!(conflicts.nearest.iter().all(|(_,p)|p[0]<2));
    }

    #[test]
    fn guide_hides_correct_blocks_and_marks_wrong_positions() {
        let clip=crate::blueprint::Blueprint::new([3,1,1],vec!["minecraft:stone".into()],vec![1;3]).unwrap();
        let view=View{clip:std::sync::Arc::new(clip),layer:Some(0),selected:None,tint_revision:0,
            marks:std::sync::Arc::new(vec![Mark::Done,Mark::Missing,Mark::Wrong])};
        let local=[0.,1.,2.].map(|x|ModelInstance::at([x,0.,0.],0xffffffff));
        let (mut batch,mut lines)=(vec![],vec![]);
        let mut conflicts=Conflicts::default();
        stage(&mut batch,&local,[17.,-53.,-12.],[0.;3],false,Some(&view),Some(&mut conflicts),Opacity::default());
        conflicts.draw(&mut lines);
        assert_eq!(batch.len(),2);
        assert_eq!(lines.len(),24);
        assert_eq!(batch[0].color,(GUIDE_MISSING_ALPHA<<24)|0x00ff_ffff);
        assert_eq!(batch[1].color,(GUIDE_WRONG_ALPHA<<24)|0x00ff_ffff);
        assert!(lines.iter().all(|l|l.color==CONFLICT_COLOR && l.width<2. && l.depth==DEPTH));
        // Proxy RGB, tint and the exact target position must survive warnings.
        let mut proxy=local[2].with_color(0xff55aa33);
        proxy.tint=0xffaa8866;
        stage(&mut batch,&[proxy],[17.,-53.,-12.],[0.;3],false,Some(&view),None,Opacity::default());
        assert_eq!(batch[0].color,0xe855aa33);
        assert_eq!(batch[0].tint,proxy.tint);
        assert_eq!(batch[0].origin,towards_camera([19.,-53.,-12.],[0.;3],GHOST_LAYER));
    }

    #[test]
    fn glass_connections_follow_the_oriented_palette_and_rotate_about_the_post() {
        let models=model_paths();
        for variant in ["glass_pane","yellow_stained_glass_pane","light_blue_stained_glass_pane"] {
            for part in ["post","side","noside"] {
                assert!(models.contains(&format!("minecraft:block/{variant}_{part}")));
            }
        }
        let name="minecraft:glass_pane[east=true,north=false,south=true,waterlogged=true,west=false]";
        let connections=pane_connections(name);
        assert_eq!(connections,[false,true,true,false]);
        let copy=ModelInstance::at([0.;3],0xffffffff);
        let parts=pane_parts(copy,connections.map(usize::from));
        assert_eq!(parts.map(|(index,_)|index),[0,1,1,0]);
        let endpoints=[[0.5,0.5,0.],[1.,0.5,0.5],[0.5,0.5,1.],[0.,0.5,0.5]];
        for ((_,part),end) in parts.into_iter().zip(endpoints) {
            assert_eq!(vertex_of(&part,[0.5;3]),[0.5;3]);
            assert_eq!(vertex_of(&part,[0.5,0.5,0.]),end);
        }
    }

    #[test]
    fn fences_and_walls_use_the_requested_connections_without_phantom_posts() {
        let fence=connected_models("minecraft:oak_fence[north=true,south=false,east=true,west=false]").unwrap();
        assert_eq!(fence,vec![("minecraft:block/oak_fence_post".into(),0),
            ("minecraft:block/oak_fence_side".into(),0),("minecraft:block/oak_fence_side".into(),1)]);
        let wall=connected_models("minecraft:stone_brick_wall[up=false,north=low,east=none,south=tall,west=none]").unwrap();
        assert_eq!(wall,vec![("minecraft:block/stone_brick_wall_side".into(),0),
            ("minecraft:block/stone_brick_wall_side_tall".into(),2)]);
        let bend=connected_models("minecraft:cobblestone_wall[up=true,north=none,east=tall,south=low,west=none]").unwrap();
        assert_eq!(bend.len(),3);
        assert_eq!(bend[0].0,"minecraft:block/cobblestone_wall_post");
        let registered=model_paths();
        for (path,_) in fence.iter().chain(&wall).chain(&bend){assert!(registered.contains(path));}
        assert!(connected_models("minecraft:stone").is_none());
        assert_eq!(model_name("minecraft:oak_fence").unwrap(),"minecraft:block/oak_fence_post");
    }

    #[test]
    fn sides_follow_their_parent_without_extra_warnings() {
        let clip=crate::blueprint::Blueprint::new([4,1,1],vec!["minecraft:glass_pane".into()],vec![1;4]).unwrap();
        let view=View{clip:std::sync::Arc::new(clip),layer:None,selected:None,tint_revision:0,
            marks:std::sync::Arc::new(vec![Mark::Done,Mark::Reorient,Mark::HalfSlab,Mark::PotOnly])};
        let posts=[0.,1.,2.,3.].map(|x|ModelInstance::at([x,0.,0.],0xffffffff));
        let sides=posts.map(|p|pane_parts(p,[0;4])[1].1);
        let (mut batch,mut lines)=(vec![],vec![]);
        let mut conflicts=Conflicts::default();
        stage(&mut batch,&posts,[1.;3],[0.;3],false,Some(&view),Some(&mut conflicts),Opacity::default());
        conflicts.draw(&mut lines);
        let primary=batch.clone();
        stage(&mut batch,&sides,[1.;3],[0.;3],false,Some(&view),None,Opacity::default());
        assert_eq!(batch.len(),3);
        assert_eq!(lines.len(),3*24);
        for (part,post) in batch.iter().zip(primary) {
            assert_eq!(post.origin,part.origin);
            assert_eq!(post.color,part.color);
            assert_ne!(post.transform,part.transform);
        }
    }

    #[test]
    fn structure_fix_bookshelf_has_a_registered_single_model_and_rotates() {
        let name="minecraft:chiseled_bookshelf[facing=east,slot_0_occupied=false]";
        let model=model_name(name).unwrap();
        assert!(model_paths().contains(&model),"{model}");
        let mut copy=ModelInstance::at([0.;3],u32::MAX);
        let mut expected=copy;
        rotate_y(&mut expected,1);
        orient_model(&mut copy,name);
        assert_eq!(copy.transform,expected.transform);
    }

    #[test]
    fn special_blocks_universal_models_and_f8() {
        use crate::special::{CHEST,LECTERN,miniature,universal};
        let [chest,lectern]=universal();
        let paths=model_paths();
        for (name,path) in [(&chest,CHEST),(&lectern,LECTERN)] {
            assert!(paths.iter().any(|p|p==path));
            assert_eq!(model_name(name).as_deref(),Some(path));
        }
        let mut faces=Vec::new();
        miniature(&mut faces,[0;3],&lectern);
        assert!(faces.is_empty()); // drawn as an ordinary SceneBlock
        for (dir,front) in [("south",[0.5,0.625,1.]),("west",[0.,0.625,0.5]),
                            ("north",[0.5,0.625,0.]),("east",[1.,0.625,0.5])] {
            let name=chest.replace("south",dir);
            let mut copy=ModelInstance::at([0.;3],0xffffffff);
            orient_model(&mut copy,&name);
            assert_eq!(vertex_of(&copy,[0.5,0.625,1.]),front);
            let mut stand=ModelInstance::at([0.;3],0xffffffff);
            orient_model(&mut stand,&lectern.replace("south",dir));
            assert_eq!(vertex_of(&stand,[0.5,0.625,0.]),front);
            faces.clear();
            miniature(&mut faces,[0;3],&name);
            assert_eq!(faces.len(),15);
            assert!(faces.iter().all(|q|q.sprite=="minecraft:entity/chest/normal" &&
                q.uv.iter().flatten().all(|v|(0.0..=1.0).contains(v))));
            assert!(faces.iter().any(|q|(0..3).all(|i|
                q.corners.iter().map(|p|f64::from(p[i])).sum::<f64>()/4.==front[i])));
        }
    }

    #[test]
    fn outline_fix_spill_reservations_and_layer() {
        use mod_api::{DrawError,WorldDrawUsage};
        use crate::survival::Guide;
        struct Viewport {usage:WorldDrawUsage,lines:Vec<WorldLine>,faces:Vec<WorldQuad>}
        impl WorldDrawContext for Viewport {
            fn usage(&self)->WorldDrawUsage {self.usage}
            fn lines(&mut self,batch:&[WorldLine])->Result<(),DrawError>{
                self.usage.lines+=batch.len() as u32;
                assert!(self.usage.lines<=self.usage.line_capacity);
                self.lines.extend_from_slice(batch);Ok(())
            }
            fn quads(&mut self,batch:&[WorldQuad])->Result<(),DrawError>{
                self.usage.quads+=batch.len() as u32;
                assert!(self.usage.quads<=self.usage.quad_capacity);
                self.faces.extend_from_slice(batch);Ok(())
            }
        }
        let data=std::fs::read("../ci/plan/FinterLab-Test.schem").unwrap();
        let clip=std::sync::Arc::new(crate::format::decode(&data,false).unwrap());
        let mut guide=Guide::new(clip.clone(),[0;3],(-64,384)).unwrap();
        guide.scan(|[x,y,z],_|if y>0 || (z==0 && x<3){Mark::Missing}else{Mark::Done});
        guide.change(1);
        let pose=crate::scene::Pose::new([0;3],0,false).unwrap().with_span(clip.span);
        let mut v=Prepared::new(pose,true,true);
        let mut opt=Settings::default();
        opt.outline.modes[1]=Display::Outline;
        opt.outline.through=true;
        opt.outline.width=4;
        opt.outline.opacity=50;
        let matrix=[1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
        let mut proj=matrix;
        proj[11]=-1.;proj[15]=0.;
        let stroke=StrokeView::new(&matrix,&proj,[800,800]);
        let eye=[3.5,3.,8.];
        let mut draw=|g:&Guide,extra:u32|{
            let mut d=Viewport{usage:WorldDrawUsage::new(7,24,4,4+extra,0,0),lines:vec![],faces:vec![]};
            let r=draw_scene(&mut d,&Scene::from_pose(pose),Mode::Ghost,[None;MATERIALS],None,eye,None,stroke,
                Some((&mut v,&clip)),&mut Scratch::default(),Some(&g.view),opt,&[],true,None);
            assert!(!r.failed());
            (d,r)
        };
        let (d,r)=draw(&guide,3);
        assert_eq!((r.copies,r.lines,r.quads,r.outlines_partial),(3,17,3,false));
        for q in &d.faces {
            assert_eq!((q.color,q.depth),(0x804295ff,WorldDepth::ThroughWalls));
            let [a,b,_,_]=q.corners;
            let pixels=(a[0]-b[0]).hypot(a[1]-b[1])*400./(eye[2]-a[2]);
            assert!((pixels-4.).abs()<1e-6);
        }
        let (limited,r)=draw(&guide,1);
        assert!(r.outlines_partial);
        assert_eq!(limited.lines,draw(&guide,1).0.lines);
        assert!(!draw(&guide,3).1.outlines_partial);
        guide.change(1);
        let (_,upper)=draw(&guide,256);
        assert_eq!(upper.copies,guide.current().total);
        assert!(!upper.outlines_partial);
        assert_eq!(edge_budget(WorldDrawUsage::new(5,100,2,20,0,0),80,9,true),(15,3));
    }

    #[test]
    fn universal_plan_combined_tracks_verified_blocks() {
        use crate::survival::{Guide,compare};
        let data=std::fs::read("../ci/plan/FinterLab-Test.schem").unwrap();
        let clip=std::sync::Arc::new(crate::format::decode(&data,false).unwrap());
        assert_eq!(clip.count,16);
        let mut guide=Guide::new(clip.clone(),[0;3],(-64,384)).unwrap();
        let settings=Settings{solid:false,..Settings::default()};
        let display=settings.outline.mode(true);
        assert!(display.models() && display.outlines());
        let cam=Camera{eye:[3.,3.,8.],min:[0.;3],frustum:None,solid:settings.solid_for(Mode::Ghost,true)};
        // One model group per material. The actual resource handles and final
        // texture sampling belong to Horizon; exercise both CPU batches here.
        let pose=crate::scene::Pose::new([0;3],0,false).unwrap().with_span(clip.span);
        let mut view=Prepared::new(pose,true,true);
        for (group,_) in clip.palette.iter().enumerate() {
            let primary=Part::new(group,ModelInstance::at([0.;3],u32::MAX),0,view.map);
            view.styles.push(Style{primary,details:vec![],approximate:false});
            view.shapes.push(Shape::Other);
            view.frame.batches.push(vec![]);
        }
        let stone=clip.palette.iter().position(|s|s=="minecraft:stone").unwrap();
        assert_eq!(model_name(&clip.palette[stone]).as_deref(),Some("minecraft:block/stone"));
        for (mark,alpha) in [(Mark::Unknown,GUIDE_UNKNOWN_ALPHA),(Mark::Missing,GUIDE_MISSING_ALPHA),
                            (Mark::Unknown,GUIDE_UNKNOWN_ALPHA)] {
            guide.scan(|_,_|mark);
            view.patch(&guide.view,&guide.changed);
            frame(&mut view,&clip,Some(&guide.view),cam,64);
            assert_eq!(view.frame.batches[stone][0].color>>24,alpha);
            assert!(view.frame.last.is_some());
        }
        for pending in [16,0,1,0] {
            guide.scan(|_,want|{
                let missing=pending==16 || pending==1 && want=="minecraft:stone";
                compare(want,if missing {"minecraft:air"}else{want})
            });
            view.patch(&guide.view,&guide.changed);
            let report=frame(&mut view,&clip,Some(&guide.view),cam,64);
            let (lines,_)=view.outline.stage(&clip,view.map,cam,Some(&guide.view),settings.outline,None,4096);
            assert_eq!((report.copies,view.frame.active.len()),(pending,pending));
            assert_eq!(lines.is_empty(),pending==0);
            if pending==1 {
                assert_eq!(view.frame.active,[stone]);
                assert_eq!(view.frame.batches[stone][0].color>>24,GUIDE_MISSING_ALPHA);
                assert_eq!(lines.len(),9); // three camera-facing sides
                assert!(lines.iter().all(|line|line.color==0xff4295ff));
            }
        }
    }

    #[test]
    fn outline_combined_errors_share_layer_and_reopen_after_correction() {
        use crate::survival::Guide;
        let clip=std::sync::Arc::new(Blueprint::new([2,2,1],vec!["minecraft:stone".into()],vec![1;4]).unwrap());
        let mut g=Guide::new(clip.clone(),[0;3],(0,2)).unwrap();
        let mut view=staged_stone(&clip,true);
        let cam=Camera{eye:[0.,2.,6.],min:[0.;3],frustum:None,solid:true};
        g.change(1);
        g.scan(|p,_|if p[0]==0 {Mark::Wrong}else{Mark::Missing});
        view.errors_only=true;
        let options=outline::Options{errors:true,..Default::default()};
        for mark in [Mark::Wrong,Mark::Done,Mark::Reorient] {
            g.scan(|p,_|if p[0]==0 {mark}else{Mark::Missing});
            view.patch(&g.view,&g.changed);
            let r=frame(&mut view,&clip,Some(&g.view),cam,64);
            let (edges,_)=view.outline.stage(&clip,view.map,cam,Some(&g.view),options,None,64);
            let expected=usize::from(mark!=Mark::Done);
            assert_eq!((r.copies,edges.len()),(expected,7*expected)); // two visible sides
        }
    }

    #[test]
    fn outline_solid_default_keeps_explicit_hologram_material_alpha(){
        let mut settings=Settings::default();
        assert!(settings.solid);
        assert!(settings.solid && settings.faces && settings.frustum);
        for mode in [Mode::All,Mode::Solid,Mode::Rings(None)] {assert!(settings.solid_for(mode,false));}
        assert!(!settings.solid_for(Mode::Ghost,false));
        assert!(settings.solid_for(Mode::Ghost,true));
        let low=Opacity::from_setting(Some(25.));
        for mark in [None,Some(Mark::Unknown),Some(Mark::Missing),Some(Mark::Wrong)]{
            assert_eq!(color_for(u32::MAX,true,mark,low),u32::MAX);
            assert!(color_for(u32::MAX,false,mark,low)<0xff00_0000);
        }
        settings.solid=false;
        assert!(!settings.solid_for(Mode::All,false));
        assert!(!settings.solid_for(Mode::Ghost,true));
        assert!(settings.solid_for(Mode::Solid,false));
    }
    #[test]
    fn opacity_settings_change_alpha_only_and_solid_and_conflict_are_unchanged() {
        let low=Opacity::from_setting(Some(25.));
        let high=Opacity::from_setting(Some(150.));
        assert_eq!(Opacity::from_setting(None),Opacity::default());
        assert_eq!(Opacity::from_setting(Some(f64::NAN)),Opacity::default());
        assert_eq!(low.color(0xff114422,128),0x20114422);
        assert_eq!(high.color(0xff114422,176),0xff114422);
        let local=[ModelInstance::at([0.;3],0xffffffff).with_color(0xff334455)];
        let mut batch=vec![];
        stage(&mut batch,&local,[0.;3],[0.;3],false,None,None,low);
        assert_eq!(batch[0].color,0x20334455);
        stage(&mut batch,&local,[0.;3],[0.;3],true,None,None,low);
        assert_eq!(batch[0].color,0xff334455);
    }

    #[test]
    fn repeated_frames_reuse_capacity_and_keep_local_model_pristine() {
        let copy=ModelInstance::at([3.,4.,5.],0xffffffff);
        let local=vec![copy;1024];
        let mut batch=Vec::new();
        let min=[17.,-53.,-12.];
        stage(&mut batch,&local,min,[0.;3],false,None,None,Opacity::default());
        let ptr=batch.as_ptr();
        for i in 0..80 {
            let eye=[i as f64,60.,10.];
            stage(&mut batch,&local,min,eye,i%2==0,None,None,Opacity::default());
            assert_eq!(batch.as_ptr(),ptr);
            assert_eq!(batch[0].origin,towards_camera([20.,-49.,-7.],eye,GHOST_LAYER));
            assert_eq!(batch[0].color,if i%2==0 {0xffffffff}else{GHOST});
            assert_eq!(local[0],copy);
        }
    }
}
