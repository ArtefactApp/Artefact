# Backend API in one page (read backend/mod.rs for the exact types)

Reach it as `data.backend` (`Box<dyn Backend>` in mock::Data; MockBackend by default, mock docs are DocIds 1..12
like data.documents; DocId(99) is a protected PDF, password "artefact").

Immediate mode, never blocks:
- Queries return `Fetch<Arc<T>>` {Pending, Ready, Failed(BackendError)}; call them every frame.
  `info(doc)` opens on first call -> DocInfo { kind, pages: Vec<PageInfo{width,height,label,rotation}> (points),
  generation, dirty, read_only, undo/redo, can_annotate, export_formats, .. }.
  `page_text(doc, page)` -> PageText (glyphs with PtRect boxes; glyph_at, nearest_glyph, word_at(x,y,slop),
  rects(range) one per line, text(range), find). Also outline, links, annotations, form_fields, sheets,
  sheet_axes, sheet_cells(CellWindow), sheet_merges, sheet_input, paragraphs(doc,page), slide_notes.
- Pixels: `request_tiles(doc, &[TileKey{page, scale: Scale::new(px_per_pt), rect: Option<PxRect>, generation}])`
  every frame (most wanted first; replaces the list; only tiles you don't hold), then
  `take_tiles(doc) -> Vec<(TileKey, Result<Image>)>`; Image is straight RGBA, opaque, for ctx.add_image.
  Same for `request_thumbnails`/`take_thumbnails` with ThumbKey{page, max_side, generation};
  `file_thumbnail(doc, max_side)` for file rows.
- Search: `search(doc, query, SearchOptions, from_page)`, `search_state(doc)` -> Option<SearchState{hits:
  Arc<Vec<SearchHit{page, rects, context}>>, pages_done, done}>, `cancel_search`.
- Edits return a `Ticket`; `take_done(ticket) -> Option<Result<String>>`: add_annotation(NewAnnotation::{Markup{page,
  kind, rects, color, opacity, contents}, Note, TextBox, Ink{strokes}}), edit_annotation(AnnotRef{page,index}, AnnotEdit),
  delete_annotation, set_fields, undo, redo, page_op(PageOp::{Rotate, Delete, Move{from,to}, InsertBlank, InsertFile,
  Extract}), save, save_as, export, set_cell, sheet_command, set_paragraph_text, edit_paragraph(doc, page, index, &ParagraphEdit{text, font, bold, italic, size, color,
  align, offset, width}) (Edit PDF, engine `text_edit`), word_command, tool(name, json).
  After an edit the doc's `generation` bumps and caches refresh themselves: key your caches on generation.
- Coordinates: PDF points, top-left origin, y down; pages 0-based; colours 0xRRGGBB.
