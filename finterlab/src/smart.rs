use crate::scene::Pos;
use mod_api::{ClientHost, CrosshairTarget, HostBlockStates};

// The ordinary game ray must actually cross the shared face of the two cells.
const FACES:[Pos;6]=[[0,-1,0],[0,1,0],[0,0,-1],[0,0,1],[-1,0,0],[1,0,0]];
fn adjacent(pos:Pos,hit:mod_api::BlockHit)->Option<(Pos,u8)> {
    let face=FACES.iter().position(|&f|f==hit.face)?;
    let mut target=pos;
    for a in 0..3 {
        let t=hit.point[a]-f64::from(pos[a]);
        if hit.inside || !t.is_finite() || match hit.face[a] {
            0=>t<=0. || t>=1.,
            n=>(t-f64::from(n.max(0))).abs()>1e-6,
        } {return None;}
        target[a]=pos[a].checked_add(hit.face[a])?;
    }
    Some((target,face as u8))
}

// Compile-only SDK probe. Never called on a live world.
#[allow(dead_code)]
fn probe(host:&mut dyn ClientHost,expected:&str)->Option<bool>{
    let CrosshairTarget::Block{pos,state,hit}=host.crosshair_target()? else{return None};
    let p=[pos.x,pos.y,pos.z];
    let (at,face)=adjacent(p,hit)?;
    let level=host.client_session().client_level()?;
    if host.block_states().replaceable(state)? || !host.block_states().is_air(level.block_state(host,at)?)? {return None;}
    let block=host.block_state_id(expected)?.block();
    let item=host.block_item(block)?;
    host.item_block(item)?;
    let slot=host.local_inventory()?.iter().take(9).position(|s|s.as_ref().is_some_and(|s|s.item()==item))? as u8;
    host.select_hotbar_slot(slot).ok()?;
    if host.local_selected_slot()!=Some(slot){return None;}
    Some(host.send_use_item_on(p,face,false))
}

#[test]
fn support_and_confirmation(){
    use crate::survival::{compare,Mark};
    use mod_api::BlockHit;
    let p=[-1,63,4];
    assert_eq!(adjacent(p,BlockHit::new([-0.5,64.,4.5],[0,1,0],false)),Some(([-1,64,4],1)));
    assert_eq!(adjacent(p,BlockHit::new([-0.5,63.5,4.5],[0,1,0],false)),None);
    let want="minecraft:oak_log[axis=x]";
    assert_eq!(compare(want,"minecraft:air"),Mark::Missing);
    assert_eq!(compare(want,"minecraft:oak_log[axis=y]"),Mark::Reorient);
    assert_eq!(compare(want,want),Mark::Done);
}
