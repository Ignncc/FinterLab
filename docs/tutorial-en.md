# FinterLab 0.9.8 · Build your first plan

[Español](tutorial-es.md) · [Download FinterLab](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8/finterlab-0.9.8.hmod) · [Practice plan](https://github.com/Ignncc/FinterLab/releases/download/v0.9.8/FinterLab-Test.schem)

The practice plan has **16 blocks across two layers**. Follow the Survival steps to learn how to place each piece, or skip to Creative to place the whole structure.

> **Check your game mode before pressing Enter.** In Survival it pins the guide. In Creative it places real blocks immediately, without a second prompt.

## 1. Install the mod and open a plan

1. Close **Horizon Nightly `c666da0`**. Open `horizon-mods/` in your instance folder. Replace any older copy of FinterLab with `finterlab-0.9.8.hmod`. Leave the file packed. Keep your settings and `horizon-mod-data/finterlab/`.
2. For a manual installation, add or update `mod.finterlab:true` in `horizon-mods.txt` next to `options.txt`. Keep the entries for your other mods. Start Horizon and open a copy of a local single-player world.
3. Press **F8 → Library → Open folder**. Copy `FinterLab-Test.schem` into that data folder. Return to the game, click **Refresh**, select the file and click **Show in world**. If a hologram is already open, switch from **Active plan** to **Library**.
4. Find a clear, level patch of ground. Press **V** and drag an arrow with the middle mouse button. Press **R** and middle-click the green ring to rotate 90° around Y. Release the button. Position the bottom layer just above the ground.

## 2. Survival: place your first block

1. Press **Enter** or select **F8 → Active plan → Pin guide**. Wait for the guide to read the terrain. In a clear, loaded area, you should see **0/16**. Press **Page Up** to isolate the 12 blocks in the bottom layer.
2. Open **F8 → Active plan → Materials**. Find stone and put a stone block on your hotbar. Close F8. Look for the stone in the corner next to the oak fence.
3. Press **J** to enable **Smart Placement**. It starts off and remembers your choice. Aim through the stone hologram at the top face of the ground beneath it. The supporting block must be real, visible and within reach.
4. Press **Use** once and keep your crosshair steady. Smart selects a suitable stack and sends one normal use action. The outline disappears once the guide verifies the placed block in the world. Release and press again for the next block. If you break the stone, the guide marks it again when it detects the change.

### Set up assistance

Open **F8 → Active plan → Smart Building**:

| Setting | How to use it |
| --- | --- |
| Smart Placement | The same switch as **J**. Turn it off to build by hand while keeping the guide visible. |
| Refill slot | **Smart Inventory** checks your hand first, then your hotbar. If the material is only in your backpack, it swaps the whole stack with your chosen slot (1–9, default 9). **Manual** uses the hotbar only. Leave the refill slot empty or put plain building blocks in it. |
| Auto orientation | On by default. Try a log in the plan. Aim at its support and let the integrated server propose the correct axis. Depending on the block, it can also set facing or top/bottom half. |
| If unsupported | **Permissive** passes the original click to the game with your held item. **Strict** blocks that assisted attempt if the orientation is unsupported. Select the correct item yourself for manual placement. |
| Visual guidance | Shows orientation hints. You can hide them while keeping auto orientation enabled. |

Refills protect tools and modified stacks. Changing targets, opening a menu or turning off Smart can cancel a pending use. A completed swap stays in place. If verification fails, check both slots and rejoin the world before continuing.

### Read outlines and finish both layers

- **O** cycles through Hologram, Outline and Combined. Survival starts in **Combined** and Creative in **Hologram**. In **F8 → Rendering → Smart Outline**, adjust colors, width, opacity, visibility through blocks and target highlighting. **Errors only** hides pending outlines. **Auto-advance** works when you complete an individual layer.
- **Blue** means pending or unchecked. **Yellow** means wrong orientation. **Red** means wrong material, quantity or connection. Use **F8 → Active plan → Error >** and `/flab status` to locate a mismatch.
- **Enter** or **Page Up** moves up; **Page Down** moves down. The top layer has 4 blocks. **Home** returns to all layers. Look for **16/16** once finished. **V** or **R** releases the guide and removes the saved position. Pin it again after moving it.
- Leave the guide pinned when you exit to save its position for that world and dimension. The guide checks the terrain again when you return. Use `/flab resume` in Survival to recover the last saved guide.

### Smart Materials: what to bring

**Plan** covers the entire structure; **Y** covers the selected layer. **Placed** counts correct work. **Pending** includes corrections. **Have** counts the hotbar and backpack, excluding equipment, offhand and chests. **Missing** deducts the items you carry and pieces you can reuse. A log facing the wrong way can be pending even if you need no extra logs. A dash means the value is unavailable.

Filter by **Missing** to gather supplies or **Pending** to find unfinished work. Switch between **Units** and **Stacks** and sort by shortage, name or total. **TSV** overwrites `horizon-mod-data/finterlab/FinterLab-materials.tsv` with all filtered pages in individual units. The WASM SDK has no system clipboard access.

## 3. Creative: place a structure and undo it

1. As the world owner, enter Creative with no other players present. Open the plan over a different clear, loaded area. Stand outside the structure and wait for section preparation to finish.
2. Open **F8 → Active plan**. **Overlay** starts on and can replace ordinary terrain. Turn it off to stop at an obstruction. Air gaps leave the terrain intact. Click **Check** or run `/flab check`.
3. Select **Place... → Confirm**. Alternatively, **Enter** places immediately. Space only places if you bind it. Keep the world open until the summary appears. In a clear area, expect **16 placed, 0 skipped and 0 rejected**.
4. **Ctrl+Z** undoes the operation in one step; **Ctrl+Y** redoes it. The session keeps up to eight steps. History tracks confirmed changes. Undo respects later block edits and can stop if container contents have changed.

`/flab cancel` requests a transfer cancellation or rollback while possible. Once entities have spawned, wait for completion and use **Ctrl+Z**. Closing the world early can leave partial changes. If confirmation is missing, check chat and inspect the area before trying again.

## 4. Limits and troubleshooting

| Situation | What to do |
| --- | --- |
| `Partial preview` | Horizon shares 16,384 model instances per view across mods and limits line drawing. Some geometry may be missing on screen. Move closer, turn the camera or isolate a layer in Survival. Overall progress and placement still use the complete imported plan. Check import warnings separately. |
| An unexpected click result | The hologram has no collision. Aim at a solid support without an inventory, next to an empty target cell. Outside an assisted target the game can use the held item normally. The SDK acknowledges sending an action; progress requires a fresh world read. |
| Special blocks | Handle doors, beds, double or trapped chests, double slabs and extended pistons manually. A single regular chest needs clear sides to avoid joining another chest. Creative places chiseled bookshelves empty and oriented. Check connections and circuits in the game. |
| Skipped or rejected blocks | Creative skips matching, protected or out-of-height blocks. Unsupported states and refused writes that leave the destination unchanged count as rejected. Failed reads or uncertain changes can stop an edit. |
| Files and models | FinterLab reads `.litematic`, Sponge `.schem` v1–3 and part of Alpha `.schematic`. It exports Sponge v3. Keep the original: complex data and scheduled events are omitted. Some models are approximations. |

These are the default key bindings. Change them under **Options → Controls → FinterLab**. If a shortcut conflicts, use **F8** or `/flab`. Type `/flab help` for commands.
