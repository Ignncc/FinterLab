//! Predict the structural properties of one ordinary, centred UseItemOn.
//! The guide palette is already rotated. Never change the hit or the player.
use crate::{Language, survival::{orientation, prop}};

// Direction indices match smart::FACES and Horizon's UseItemOn face ids.
pub(crate) const NAMES:[&str;6]=["down","up","north","south","west","east"];
const AXES:[&str;3]=["y","z","x"];

#[derive(Clone,Copy,Default,PartialEq,Eq,Debug)]
pub struct Look {
    horizontal:Option<u8>,
    nearest:Option<u8>,
}
impl Look {
    pub fn read(rotation:Option<[f32;2]>)->Self {
        let Some([yaw,pitch])=rotation else{return Self::default()};
        if !yaw.is_finite() || !(-90.0..=90.0).contains(&pitch){return Self::default();}
        // Horizon uses from_y_rot for horizontal blocks and ordered_by_nearest
        // for six-way blocks. Refuse ties and the small band where rounding or
        // the game's lookup-table trigonometry might choose a different face.
        let yaw=yaw.rem_euclid(360.).to_radians();
        let (sin,cos)=yaw.sin_cos();
        let (v,h)=pitch.to_radians().sin_cos();
        let x=if sin>0. {4}else{5};
        let z=if cos>0. {3}else{2};
        let horizontal=((sin.abs()-cos.abs()).abs()>0.01)
            .then_some(if sin.abs()>cos.abs(){x}else{z});
        let gap=v.abs()-h*sin.abs().max(cos.abs());
        let nearest=if gap>0.01 {Some(if v>0. {0}else{1})}
            else if gap< -0.01 {horizontal}else{None};
        Self{horizontal,nearest}
    }
}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub enum Rule {
    Plain,
    Axis(u8),
    Horizontal(u8),
    Chest(u8), // actual facing, needed for both lateral neighbours
    Nearest(u8),
    Slab(bool),
    Stair(bool,u8),
    Trapdoor(bool,u8),
    Manual,
}

impl Rule {
    pub fn automatic(self)->bool { !matches!(self,Self::Plain|Self::Manual) }

    // Only these keys may come from a plan. Never copy power, inventory,
    // water, stair corners, piston extension or other simulated properties.
    pub fn keys(self)->&'static [&'static str] {
        match self {
            Self::Axis(_)=>&["axis"],
            Self::Horizontal(_)|Self::Chest(_)|Self::Nearest(_)=>&["facing"],
            Self::Slab(_)=>&["type"],
            Self::Stair(..)|Self::Trapdoor(..)=>&["half","facing"],
            _=>&[],
        }
    }
    pub fn read(state:&str)->Self {
        use Rule::*;
        let (id,properties)=state.split_once('[').unwrap_or((state,""));
        let facing=||NAMES.iter().position(|&n|Some(n)==prop(state,"facing")).map(|i|i as u8);
        let horizontal=||facing().filter(|&v|v>=2);
        let top=|key|match prop(state,key) {Some("top")=>Some(true),Some("bottom")=>Some(false),_=>None};
        if let Some(id)=id.strip_prefix("minecraft:") {
            if id=="chest" {
                return if prop(state,"type")==Some("single") {
                    horizontal().map_or(Manual,Chest)
                }else{Manual};
            }
            if matches!(id,"vine"|"glow_lichen"|"sculk_vein"|"resin_clump"|"trapped_chest") ||
                id.ends_with("_door") || id.ends_with("_bed") {return Manual;}
            if id.ends_with("_log") || id.ends_with("_wood") || id.ends_with("_hyphae") ||
                matches!(id,"crimson_stem"|"warped_stem"|"stripped_crimson_stem"|"stripped_warped_stem"|
                    "quartz_pillar"|"purpur_pillar"|"bone_block"|"hay_block"|"bamboo_block"|"stripped_bamboo_block") {
                return AXES.iter().position(|&v|Some(v)==prop(state,"axis")).map_or(Manual,|i|Axis(i as u8));
            }
            if id.ends_with("_glazed_terracotta") || matches!(id,"furnace"|"blast_furnace"|"smoker"|
                "lectern"|"loom"|"stonecutter"|"carved_pumpkin"|"jack_o_lantern"|"chiseled_bookshelf") {
                return horizontal().map_or(Manual,|d|Horizontal(d^1));
            }
            if matches!(id,"barrel"|"dispenser"|"dropper"|"piston"|"sticky_piston"|"observer") {
                if prop(state,"extended")==Some("true"){return Manual;}
                return facing().map_or(Manual,|d|Nearest(if id=="observer"{d}else{d^1}));
            }
            if id.ends_with("_slab") {return top("type").map_or(Manual,Slab);}
            if id.ends_with("_stairs") || id.ends_with("_trapdoor") {
                let (Some(t),Some(d))=(top("half"),horizontal()) else{return Manual};
                return if id.ends_with("_stairs") {Stair(t,d)}else{Trapdoor(t,d)};
            }
        }
        // Unknown directional states, multipart blocks and rails are
        // manual. Wall/fence/pane connections are maintained by the world.
        if properties.split(',').any(|pair|pair.split_once('=').is_some_and(|(k,_)|
            matches!(k,"axis"|"facing"|"half"|"type"|"part"|"hinge"|"rotation"|"face"|
                "attachment"|"hanging"|"orientation"|"vertical_direction"|"shape"))) {Manual}
        else {Plain}
    }

    pub fn allows(self,face:u8,previous:Look,now:Look)->bool {
        use Rule::*;
        if face>=6 {return false;}
        let horizontal=|d|previous.horizontal==Some(d) && now.horizontal==Some(d);
        // Cursor Y is exactly 0.5 on a side: Horizon chooses bottom.
        match self {
            Plain=>true,
            Manual=>false,
            Axis(a)=>face/2==a,
            Horizontal(d)=>horizontal(d),
            Chest(d)=>horizontal(d^1),
            Nearest(d)=>previous.nearest==Some(d) && now.nearest==Some(d),
            Slab(top)=>top==(face==0),
            Stair(top,d)=>top==(face==0) && horizontal(d),
            Trapdoor(top,d) if face>=2=>!top && d==face,
            Trapdoor(top,d)=>top==(face==0) && horizontal(d^1),
        }
    }

    pub fn hint(self,state:&str,face:u8,lang:Language)->String {
        use Rule::*;
        let direction=|d:u8|if lang==Language::Spanish {
            ["abajo","arriba","norte","sur","oeste","este"][d as usize]
        }else{NAMES[d as usize]};
        let look=|d|format!("{} {}",lang.text("Mira","Look"),direction(d));
        let half=|top|if top {lang.text("Superior: cara inferior","Top: underside")}
            else {lang.text("Inferior: cara superior o lateral","Bottom: upper or side face")};
        match self {
            Plain=>String::new(),
            Axis(a)=>[lang.text("Eje Y: arriba/abajo","Y axis: up/down"),
                lang.text("Eje Z: norte/sur","Z axis: north/south"),
                lang.text("Eje X: este/oeste","X axis: east/west")][a as usize].into(),
            Horizontal(d)|Nearest(d)=>look(d),
            Chest(d)=>look(d^1),
            Slab(t)=>half(t).into(),
            Stair(t,d)=>format!("{} · {}",look(d),half(t)),
            Trapdoor(false,d) if face>=2=>format!("{} {}",lang.text("Inferior: cara","Bottom: face"),direction(d)),
            Trapdoor(t,d)=>format!("{} · {}",look(d^1),if t {half(true)}
                else {lang.text("Inferior: cara superior","Bottom: upper face")}),
            Manual=>{
                let detail=orientation(state,lang);
                if detail.is_empty() {lang.text("Coloca a mano","Place manually").into()}
                else {format!("{} {detail}",lang.text("A mano:","Manual:"))}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::Pose,survival::{Mark,compare}};

    fn ok(state:&str,face:u8,yaw:f32,pitch:f32)->bool {
        let look=Look::read(Some([yaw,pitch]));
        Rule::read(state).allows(face,look,look)
    }

    #[test]
    fn log_axes_follow_the_transformed_palette_in_all_rotations_and_mirrors() {
        for turn in 0..24 {
            for mirror in [false,true] {
                let pose=Pose::new([0;3],turn,mirror).unwrap();
                let log=pose.names()[4];
                let from=pose.remap([0;3]);
                let to=pose.remap([1,0,0]);
                for (face,axis) in [1,1,2,2,0,0].into_iter().enumerate() {
                    assert_eq!(ok(log,face as u8,0.,0.),from[axis]!=to[axis]);
                }
            }
        }
    }

    #[test]
    fn furnace_uses_horizontal_look_but_barrel_and_piston_use_dominant_axis() {
        for (yaw,front) in [(0.,"north"),(90.,"east"),(-90.,"west"),(540.,"south")] {
            for id in ["furnace","smoker","blast_furnace","stonecutter","blue_glazed_terracotta"] {
                let state=format!("minecraft:{id}[facing={front}]");
                assert!(ok(&state,1,yaw,78.));
                assert!(!ok(&state,1,yaw+90.,0.));
            }
            for id in ["barrel","dispenser","piston","sticky_piston"] {
                let state=format!("minecraft:{id}[facing={front}]");
                assert!(ok(&state,4,yaw,23.));
                assert!(!ok(&state,4,yaw,78.));
                assert!(ok(&format!("minecraft:{id}[facing=down]"),2,yaw,-75.));
            }
        }
        assert!(ok("minecraft:observer[facing=up]",0,0.,-85.));
        assert!(ok("minecraft:observer[facing=east]",2,-90.,0.));
        assert!(!ok("minecraft:observer[facing=down]",1,0.,-85.));
        assert!(!ok("minecraft:piston[extended=true,facing=north]",1,0.,0.));
    }

    #[test]
    fn ambiguous_or_unsynchronised_look_does_not_authorize_directional_use() {
        let south=Look::read(Some([0.,0.]));
        let rule=Rule::read("minecraft:furnace[facing=north]");
        for r in [None,Some([f32::NAN,0.]),Some([0.,91.]),Some([45.,0.]),Some([90.,0.])] {
            let other=Look::read(r);
            assert!(!rule.allows(1,other,south));
            assert!(!rule.allows(1,south,other));
        }
        assert!(!ok("minecraft:observer[facing=south]",1,0.,45.));
        assert!(!ok("minecraft:stone",6,0.,0.));
    }

    #[test]
    fn centred_hits_choose_slab_and_stair_halves_on_all_faces() {
        for face in 0..6 {
            for half in ["top","bottom"] {
                let valid=(face==0)==(half=="top");
                let slab=format!("minecraft:stone_slab[type={half}]");
                let stairs=format!("minecraft:oak_stairs[facing=south,half={half},shape=inner_left]");
                assert_eq!(ok(&slab,face,90.,0.),valid);
                assert_eq!(ok(&stairs,face,0.,0.),valid);
                assert!(!ok(&stairs,face,180.,0.));
            }
        }
        assert_eq!(Rule::read("minecraft:stone_slab[type=double]"),Rule::Manual);
    }

    #[test]
    fn trapdoor_sides_use_the_normal_and_vertical_faces_use_opposite_yaw() {
        let lower="minecraft:oak_trapdoor[facing=north,half=bottom]";
        let upper="minecraft:iron_trapdoor[half=top,facing=north]";
        assert!(ok(lower,2,180.,0.));
        assert!(!ok(lower,3,0.,0.));
        assert!(ok(lower,1,0.,0.));
        assert!(!ok(lower,1,90.,0.));
        assert!(!ok(upper,2,0.,0.));
        assert!(ok(upper,0,0.,0.));
        assert!(!ok(upper,1,0.,0.));
    }

    #[test]
    fn multipart_and_unknown_states_only_offer_instructions() {
        for id in ["oak_door[half=lower,hinge=left,facing=east]","chest[type=left,facing=north]",
            "trapped_chest[facing=east,type=left]","red_bed[part=foot,facing=south]",
            "oak_slab[type=double]","piston[extended=true,facing=east]",
            "ladder[facing=north]","crafter[orientation=north_up]","oak_sign[rotation=4]"] {
            let name=format!("minecraft:{id}");
            let rule=Rule::read(&name);
            assert_eq!(rule,Rule::Manual);
            for face in 0..6 {assert!(!ok(&name,face,0.,0.));}
            assert!(rule.hint(&name,1,Language::English).starts_with("Manual: "));
            assert!(rule.hint(&name,1,Language::Spanish).starts_with("A mano: "));
        }
        assert_eq!(Rule::read("other:oak_log[axis=x]"),Rule::Manual);
    }

    #[test]
    fn neighbour_updates_do_not_mask_a_wrong_structural_direction() {
        for block in ["oak_fence","cobblestone_wall","glass_pane"] {
            let wanted=format!("minecraft:{block}[north=true]");
            let found=format!("minecraft:{block}[north=false]");
            assert_eq!(Rule::read(&wanted),Rule::Plain);
            assert_eq!(compare(&wanted,&found),Mark::Done);
        }
        let stairs="minecraft:oak_stairs[facing=north,half=top,shape=straight]";
        assert_eq!(compare(stairs,&stairs.replace("straight","outer_left")),Mark::Done);
        assert_eq!(compare(stairs,&stairs.replace("north","south")),Mark::Reorient);
        assert_eq!(compare(stairs,&stairs.replace("top","bottom")),Mark::Reorient);
    }
}
