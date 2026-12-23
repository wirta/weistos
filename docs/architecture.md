# How Weistos works

The binary starts in [src/main.rs](../src/main.rs). eframe drives an immediate-mode egui window. [src/art.rs](../src/art.rs) owns document data and produces geometry, pixels and SVG. [src/tests.rs](../src/tests.rs) is compiled into the binary's test module and can exercise private editor methods.

## State and ownership

| Owner | Lifetime and contents |
| --- | --- |
| `Art` | Saved document. Canvas dimensions in pixels, background RGB, layers ordered bottom to top, active layer index. |
| `Layer` | Name, visibility, ordered marks. The panel lists the highest layer first. |
| `Mark` | RGB, an `ink` flag and shared vector geometry. Ink participates in fill boundaries. Shading does not. |
| `Studio` | Current document, file path, undo and redo stacks, dirty flag, tool settings, selection, clipboard, drag, camera, dialogs and texture cache. |

Geometry nests as `Shapes -> Shape -> ring -> [f64; 2]`. A shape's first ring is the exterior. Further rings describe holes. The rings close implicitly. History and preview clones share `Arc<Shapes>`. Use copy-on-write for transforms. Edits to one state must leave earlier snapshots unchanged.

## From input to a committed edit

1. `Studio::update` handles keyboard commands and calls `workspace` in [src/interface.rs](../src/interface.rs). The rail stays visible when the inspector collapses. The inset surface reserves a header and footer and clips `canvas` to the drawing area. Fit follows window and sidebar changes until the user pans or zooms manually.
2. `pointer` converts screen points into document coordinates with `(position - page.min) / zoom`. Pan is in screen points. Weight and stored vertices are in canvas pixels. Only rasterization needs display pixel density.
3. A press creates a `Drag`. Its `Action` holds gesture-specific data. The button decides whether the edit adds or subtracts. Pointer movement updates the preview. For Color, the enclosed region is computed once at press.
4. `canvas` previews edits by applying the drag to a document clone. On release `finish` calls the same `apply` function, checkpoints the old document and installs the result. Box selection and pan have no document history. Esc discards a preview.
5. `checkpoint` clears redo, marks the project dirty and invalidates the cached view. History holds up to 100 undo snapshots. Cache identity depends on visible rectangle, page and display scale. If an edit seems invisible until zoom changes, check invalidation of `Studio::view`.

When adding a tool, connect its toolbar entry, shortcut, status hint, press and movement rules, preview, commit and cancellation. Keep destructive edits on the active visible layer. Test both mouse buttons when applicable.

## Geometry and coloring

- `line` creates a filled polygon with semicircular caps. Equal endpoints make a dot. `Layer::paint` appends a colored mark or subtracts the eraser polygon from each overlapping mark with i_overlay. It drops fully removed marks.
- `Art::enclosed` clips visible ink to the page, subtracts it from a padded rectangle and finds the component containing the initial click. The component touching the outer frame is excluded. Open contours and seeds on the ink return no area.
- `shade` intersects a freehand loop with the seeded region using even-odd fill. Fewer than three sampled points fill the whole region. A lasso can cross the outline without painting adjacent regions. Previous shading stays out of the boundary calculation.
- Selection moves intersecting fragments. The editor copies the intersection, subtracts the original region, transforms the fragments and appends them to the layer. The bottom-right handle scales relative to the top left. Copy writes SVG text to the OS clipboard. Paste uses an internal vector copy.
- Canvas resize changes dimensions only. Geometry beyond the edge remains stored. Re-expanding reveals it again.

## Files and rendering

`Studio::toggle_fullscreen` saves the editor camera and maximized state in `WindowedView`. Clear maximization before requesting fullscreen on Windows so the client area includes the taskbar region. The fullscreen branch of `workspace` renders only the edge-to-edge canvas and the exit control. The control's hit area is excluded from drawing. Windows prefers wgpu's DirectX 12 backend because other backends left stale window-sized frames on the test display. Verify the bottom row and exit action from both restored and maximized windows, including repeated transitions.

`.weistos` contains JSON serialized by serde. `Art::valid` checks dimensions (1 through 8192 per axis), active index and geometry before opening. Missing background defaults to white. Keep file replacement and unsaved-change prompts in `Studio`.

The viewport paints the chosen background or checkerboard underneath a transparent tiny-skia raster. `Art::raster` is also the PNG renderer, with unit zoom and zero offset for export. SVG writes vector paths with even-odd fill, grouped by visible layer. Both exports omit hidden layers, background preview and UI overlays. Only saving a project updates its path and clears dirty state.

## Where to test

Use `face()` and `pixel()` for compact geometry fixtures. Assert both the target and an unaffected point. For input bugs copy the egui frame pattern in `canvas_pointer_preview_commit_and_erase`. For zoom use `wheel_shortcuts_keep_the_point_under_the_cursor`. Serialization tests should include both legacy input and an edited document. Native dialogs and actual window appearance need a desktop check.
