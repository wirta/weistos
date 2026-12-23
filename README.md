# Weistos

A small Rust vector editor for sculpting shapes with straight lines.

**Windows x64** · [Download the latest release](https://github.com/wirta/weistos/releases/latest). Extract the ZIP and open `weistos.exe`.

To build from source, install stable Rust and run `cargo build --release --locked`. The Windows executable is `target\release\weistos.exe`. See [AGENTS.md](AGENTS.md) for development checks and the [architecture guide](docs/architecture.md) for implementation details.

## Draw

Click **Resize** at the bottom left or press Ctrl+E to change the current canvas dimensions. The top left stays fixed. Shrinking hides the excess artwork, and enlarging restores it.

Use the **Ink** and **Background** pickers, or left-click a swatch for ink and right-click for background. Erasing reveals lower layers first, then the background. The project saves this color. The checkerboard lets you inspect transparency.

Choose **Line** (L). Hold the left mouse button to place the first endpoint, drag to aim, then release to commit. Click for a dot. Right-drag cuts an equally wide transparent stroke through the active layer. Hold Shift to snap to 45-degree increments. Click the large ink sample to choose a custom color.

- **Alt + wheel** changes the weight in canvas pixels.
- **Ctrl + wheel** zooms around the pointer. Ctrl+0 fits the canvas.
- **Space + drag**, the middle button, or **Pan** (H) moves the view.
- **Esc** cancels a preview or deselects. Ctrl+Z undoes and Ctrl+Y redoes.

## Shade a face

1. Close the outline with overlapping lines. Interior marks such as eyes can stay visible.
2. Add a layer, pick a shadow color and choose **Color** (C).
3. Start inside the face and trace a loop across the edge. Release to close the loop with a straight segment. Only the part in the starting region is painted.
4. For a solid fill, click inside instead. Right-drag removes color from the active layer within the same boundary.

All visible Line marks define boundaries. Earlier Color marks do not. If the region connects to the outside, close the gap first. A line that divides the outline completely creates two separate regions.

## Select and save

Use **Select** (S) to drag a rectangle. Move the enclosed artwork by dragging inside or resize it with the lower-right handle. Ctrl+A selects the page. Ctrl+C, Ctrl+X, Ctrl+V and Delete work on the active layer. Copy puts SVG text on the system clipboard. Paste uses the most recent selection copied within Weistos.

Use **Save** (Ctrl+S) for editable `.weistos` projects with layers. Ctrl+Shift+S saves another copy. Ctrl+N creates a canvas and Ctrl+O opens a project.

Click **Export** and choose **SVG vector** for paths grouped by visible layer or **PNG image** for a raster image at canvas size. Round caps use polygonal arcs. Both formats keep transparency. The background preview and checkerboard are excluded.
