"""Audit the exact deliverable after the official SDK package check."""
from pathlib import Path
import hashlib
import json
import os
import tomllib
import zipfile

root = Path("finterlab")
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
package = root / "target/horizon-mod/finterlab.hmod"
with zipfile.ZipFile(package) as archive:
    names = archive.namelist()
    assert archive.testzip() is None and len(names) == len(set(names))
    assert all(not name.endswith((".dll", ".dylib", ".so")) for name in names)
    manifest = tomllib.loads(archive.read("horizon-mod.toml").decode())
    cargo = tomllib.loads(archive.read("Cargo.toml").decode())["package"]
    uses = json.loads(archive.read("uses.json"))
    wasm = archive.read("mod.wasm")
    assert manifest["id"] == "finterlab"
    assert manifest["side"] == "both" and manifest["api"] == "0.2"
    assert manifest["version"] == cargo["version"] == version
    assert manifest["capabilities"] == ["registries"]
    assert uses["made_for"] == cargo["metadata"]["horizon"]["sdk"] == os.environ["HORIZON"]
    assert not {"internals", "native"}.intersection(manifest)
    assert wasm.startswith(b"\0asm") and hashlib.sha512(wasm).hexdigest() == manifest["wasm"]["sha512"]
    entries = [e["id"] for e in uses["entries"]]
    for token in ["LevelRef::set_block", "LevelRef::height", "is_singleplayer_owner", "draw_model_instances", "WorldDrawContext::lines", "WorldDrawContext::quads",
                  "RenderAssets::model", "DrawContext::item_stack", "mouse_button_pre", "submit_custom_geometry", "screen_render_post", "mod_screen_open", "open_folder", "draw_scene", "draw_scene_with_quads", "ConfigFiles::list", "input_key", "screen_key_pressed_pre", "mod_key",
                  "hook:interaction_key_mapping_triggered", "::crosshair_target", "::local_inventory", "::local_rotation",
                  "::max_stack_size", "::translate", "::set_keybind", "::millis", "screen_mouse_dragged_pre",
                  "screen_mouse_button_released_pre", "text_scaled", "DrawContext::fill", "DrawContext::text_width",
                  "hook:right_click_block", "hook:entity_place", "state_for_placement",
                  "::block_item", "::item_block", "::select_hotbar_slot", "::send_use_item_on",
                  "::swap_inventory_slots", "MenuRef::carried", "MenuRef::slot", "PlayerRef::container_menu"]:
        assert any(token.lower() in e.lower() for e in entries), token
    for forbidden in ["::set_inventory_slot", "::set_carried", "::set_slot", "::set_targeting", "::send_command", "::execute_command",
                      "::set_local_rotation", "::set_mouse_grabbed", "::send_chat", "::use_item_on_block", "::place_block"]:
        assert not any(forbidden in e for e in entries), forbidden
    for path in root.glob("src/*.rs"):
        assert archive.read("src/"+path.name) == path.read_bytes()
    assert archive.read("README.md") == (root / "README.md").read_bytes()
    chest = "assets/finterlab/models/block/closed_chest.json"
    assert archive.read(chest) == (root / chest).read_bytes()
    lang = Path("assets/finterlab/lang")
    english = json.loads((root / lang / "en_us.json").read_bytes())
    spanish = json.loads((root / lang / "es_es.json").read_bytes())
    assert english.keys() == spanish.keys()
    for locale in ("en_us", "es_es", "es_ar", "es_cl", "es_ec", "es_mx", "es_uy", "es_ve"):
        actual = json.loads(archive.read((lang / f"{locale}.json").as_posix()))
        assert actual == (english if locale == "en_us" else spanish), locale
    print("WASM", len(wasm), "bytes")
    print("Horizon calls", sorted(e for e in entries if e.startswith(("handle:", "hook:", "host:", "draw:"))))
digest = hashlib.sha256(package.read_bytes()).hexdigest()
out = Path("dist")
out.mkdir(exist_ok=True)
destination = out / f"finterlab-{version}.hmod"
destination.write_bytes(package.read_bytes())
if "GITHUB_ENV" in os.environ:
    with open(os.environ["GITHUB_ENV"], "a") as env:
        print(f"FINTERLAB_VERSION={version}", file=env)
print("SHA256", digest, destination.name)
