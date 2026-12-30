//! The library's drawing (ADR 0017 U4): the Catalog, Collections, Folders,
//! Favourites and Recent sections with their rows, what a click in them asks the program for, and
//! dragging a folder onto another.

use std::collections::HashSet;
#[cfg(windows)]
use std::path::Path;
use std::path::PathBuf;

use eframe::egui;
use rawstride::collection_window::{GroupList, RuleFolders};
use rawstride::icons::{LibraryIcon, icon_colour, icon_of_drive, icon_shapes};
use rawstride::library::{FolderList, Library, TreeRowKind};
use rawstride::library_catalog::{
    CatalogRow, CatalogRowAction, CatalogRowId, CollectionRow, CollectionTree, CollectionTreeRow,
    GroupRow, LibraryCatalog,
};
use rawstride::library_text::{
    CollectionText, LibraryText, catalog_opening_hover, collection_text, library_text,
};
use rawstride::{
    CatalogKind, CatalogState, CatalogText, CollectionId, ColumnState, Command, FolderText,
    GroupId, LibraryMode, NumberedRow, Palette, ShellSettings, SmartCollections, ViewMode,
    catalog_search_error_text, catalog_state_text, catalog_text, command_text, palette,
};
use rawstride_catalog::CatalogError;
#[cfg(windows)]
use rawstride_metadata::folder::Refusal;

use crate::{
    BandItem, BandSection, Loupe, MAP_DRAG_PILE_OFFSET, band_menu, band_symbol, column_note,
    draw_band_with, folder_items, library_focus_outline,
};

/// A section of the library (U4-Q7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LibrarySection {
    Catalog,
    Collections,
    Folders,
    Favourites,
    Recent,
}

pub(crate) enum FoldersOpen {
    Path {
        path: PathBuf,
        new_tab: bool,
        mode: Option<ViewMode>,
    },
}

/// What was clicked in the library, done after the column is drawn (`Loupe::library_action`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LibraryAction {
    ShowMode(LibraryMode),
    /// A folder in the tree, a favourite or a recent folder (U4-Q6).
    Open(PathBuf),
    /// A catalog root not found at its own place, opened where it is now (`CatalogRowAction::Open`):
    /// in Catalog it opens as a catalog tab when it lies under a root (T621).
    OpenFromOutside(PathBuf),
    OpenCatalog(CatalogKind),
    /// The menu of the plus sign on the heading of Collections (ADR 0030 K-Q180, K-Q190).
    NewCollection,
    NewGroup,
    /// "Edit…" and "Remove…" on a collection (ADR 0030 K-Q181, K-Q185).
    EditCollection(CollectionId),
    RemoveCollection(CollectionId),
    /// A group's triangle, which folds and unfolds it, and its name, which opens its tab and never
    /// folds it (ADR 0030 K-Q189).
    ToggleGroup(GroupId),
    OpenGroup(GroupId),
    /// "Rename…" and "Remove…" on a group (ADR 0030 K-Q192, K-Q223).
    RenameGroup(GroupId),
    RemoveGroup(GroupId),
    /// "Move to Group…" on a collection or a group (ADR 0030 K-Q190).
    MoveToGroup(NumberedRow),
    /// The rows of Collections have been drawn with the row to scroll to, if it is there.
    ScrolledToCollection,
    /// A triangle in the tree.
    Toggle(PathBuf),
    ToggleCatalogRow(CatalogRowId),
    ScrolledToCatalog,
    /// "Locate Folder…" on a catalog folder that was not found (T533).
    LocateFolder {
        volume_key: String,
        path: String,
    },
    /// "This Volume Moved to…" on a disk that is not connected (T538).
    MoveVolume {
        volume_key: String,
    },
    /// "Remove from Catalog…" on a folder that is gone from its disk (T663).
    RemoveFolder {
        volume_key: String,
        path: String,
    },
    Rename(PathBuf),
    MoveFolder(PathBuf),
    DeleteFolder(PathBuf),
    AddFavourite(PathBuf),
    RemoveFavourite(PathBuf),
    ClearRecent,
    /// "Refresh" or F5.
    Refresh,
    RefreshCatalog,
    ToggleSection(LibrarySection),
}

/// How far each level of the tree is indented, in points.
pub(crate) const TREE_INDENT: f32 = 12.0;
/// The space between a library row's icon and its name, in points (U19-Q8).
pub(crate) const ICON_GAP: f32 = 8.0;
/// The share of the column's height each section's scroll area may take when it is long: the
/// tree, then each list.
const TREE_HEIGHT_SHARE: f32 = 0.45;
const LIST_HEIGHT_SHARE: f32 = 0.2;

#[derive(Clone, PartialEq, Eq)]
enum FolderKey {
    Path(PathBuf),
    Catalog(CatalogRowId),
}

#[cfg(windows)]
impl FolderKey {
    fn resolve(&self) -> Option<PathBuf> {
        match self {
            Self::Path(path) => Some(path.clone()),
            Self::Catalog(id) => id.connected_folder(),
        }
    }

    fn source(&self) -> Result<PathBuf, String> {
        let path = self.resolve().ok_or_else(|| {
            let path = match self {
                Self::Catalog(CatalogRowId::Folder { path, .. }) => Path::new(path),
                _ => Path::new(""),
            };
            rawstride::refusal_text(path, &Refusal::Missing)
        })?;
        Loupe::move_folder_source(&path)
    }

    fn target(&self, source: &Path) -> Result<PathBuf, String> {
        let path = self
            .resolve()
            .ok_or_else(|| rawstride::folder_target_reason(&Refusal::Missing).to_owned())?;
        match Loupe::move_target_reason(source, &path) {
            Some(reason) => Err(reason),
            None => Ok(path),
        }
    }
}

pub(crate) struct LibraryDrag {
    drag: rawstride::FolderDrag<FolderKey>,
    click: LibraryAction,
    scroll: Option<(LibrarySection, f32)>,
}

struct TreeContents {
    row: egui::Response,
    triangle: Option<(egui::Response, bool)>,
    icon: Option<(LibraryIcon, egui::Rect)>,
    name: egui::Pos2,
    galley: std::sync::Arc<egui::Galley>,
}

impl TreeContents {
    fn paint(self, ui: &mut egui::Ui, selected: bool, colours: &Palette) {
        if let Some((icon, square)) = self.icon {
            ui.painter().extend(icon_shapes(
                icon,
                square,
                icon_colour(icon, false, selected, colours),
            ));
        }
        let text = if selected {
            colours.selection_text
        } else {
            colours.text
        };
        ui.painter().galley(self.name, self.galley, text);
        library_focus_outline(ui, &self.row, colours, selected);
        if let Some((triangle, expanded)) = self.triangle {
            paint_tree_triangle(ui, &triangle, expanded, selected, colours);
            library_focus_outline(ui, &triangle, colours, selected);
        }
    }
}

struct FolderHit {
    key: FolderKey,
    name: String,
    collapsed: bool,
    rect: egui::Rect,
    painter: egui::Painter,
    background: egui::layers::ShapeIdx,
}

/// Collect just the row and scroll area under the pointer. The background slot
/// lets the check run after layout and still paint behind the icon and text.
pub(crate) struct LibraryPointer {
    enabled: bool,
    active: Option<LibraryDrag>,
    hit: Option<FolderHit>,
    selected: Option<Box<(egui::Ui, TreeContents)>>,
    area: Option<(LibrarySection, egui::Rect, f32)>,
}

impl LibraryPointer {
    fn sense(&self) -> egui::Sense {
        if self.enabled {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::click()
        }
    }

    fn clicked(
        &mut self,
        response: &egui::Response,
        triangle: Option<&egui::Response>,
        source: impl FnOnce() -> (FolderKey, LibraryAction),
    ) -> bool {
        let pointer_click = response.clicked_by(egui::PointerButton::Primary);
        let claimed = response.id.with("folder-drag-press");
        // egui can give the triangle the click and its parent row the drag.
        if !triangle.is_some_and(egui::Response::is_pointer_button_down_on)
            && (response.is_pointer_button_down_on() || pointer_click)
            && let Some(pos) = response.ctx.input(|i| {
                i.pointer
                    .primary_pressed()
                    .then(|| i.pointer.press_origin().or(i.pointer.interact_pos()))
                    .flatten()
            })
        {
            // Ownership lasts through release even if a command becomes blocked
            // or unblocked, or Escape cancels the gesture in between.
            response
                .ctx
                .data_mut(|d| d.insert_temp(claimed, self.enabled));
            if !self.enabled {
                return response.clicked();
            }
            let (key, click) = source();
            let mut drag = rawstride::FolderDrag::default();
            drag.press(key, (pos.x, pos.y));
            self.active = Some(LibraryDrag {
                drag,
                click,
                scroll: None,
            });
        }
        // Keyboard and accessibility activation still belong to egui.
        response.clicked()
            && (!pointer_click
                || !response
                    .ctx
                    .data(|d| d.get_temp::<bool>(claimed).unwrap_or_default()))
    }

    fn tree_contents(
        &mut self,
        ui: &mut egui::Ui,
        contents: TreeContents,
        selected: bool,
        colours: &Palette,
    ) -> bool {
        let focused = contents.row.has_focus()
            || contents
                .triangle
                .as_ref()
                .is_some_and(|(t, _)| t.has_focus());
        // Only a selected target needs the result of the check before we can
        // choose its foreground colours. Keep its scroll area's clip and style.
        if selected
            && self
                .hit
                .as_ref()
                .is_some_and(|h| h.rect == contents.row.rect)
        {
            let child = ui.new_child(egui::UiBuilder::new().max_rect(contents.row.rect));
            self.selected = Some(Box::new((child, contents)));
        } else {
            contents.paint(ui, selected, colours);
        }
        focused
    }

    fn target(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        key: impl FnOnce() -> FolderKey,
        name: &str,
        collapsed: bool,
    ) {
        if self.active.is_some() && ui.rect_contains_pointer(response.rect) {
            self.hit = Some(FolderHit {
                key: key(),
                name: name.to_owned(),
                collapsed,
                rect: response.rect,
                painter: ui.painter().clone(),
                background: ui.painter().add(egui::Shape::Noop),
            });
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        section: LibrarySection,
        mut area: egui::ScrollArea,
        rows: impl FnOnce(&mut egui::Ui, &mut Self) -> bool,
    ) -> bool {
        if let Some((which, offset)) = self.active.as_ref().and_then(|d| d.scroll)
            && which == section
        {
            area = area.vertical_scroll_offset(offset);
        }
        let previous_hit = self.hit.take();
        let output = area.show(ui, |ui| rows(ui, self));
        let visible = output.inner_rect.intersect(ui.clip_rect());
        if ui.rect_contains_pointer(visible) {
            self.area = Some((section, visible, output.state.clamped_offset().y));
        } else {
            self.hit = previous_hit;
        }
        output.inner
    }
}

impl Loupe {
    pub(crate) fn library_pointer(&mut self) -> LibraryPointer {
        let enabled = cfg!(windows) && !self.dialog_open() && self.folder_blocked().is_none();
        let active = self.folder_drag.take().filter(|_| enabled);
        LibraryPointer {
            enabled,
            active,
            selected: None,
            hit: None,
            area: None,
        }
    }

    pub(crate) fn finish_library_pointer(
        &mut self,
        ctx: &egui::Context,
        mut pointer: LibraryPointer,
        actions: &mut Vec<LibraryAction>,
    ) {
        let hover = self.handle_library_pointer(ctx, &mut pointer, actions);
        let colours = palette(self.settings.shell.theme);
        let marked = pointer.hit.filter(|_| hover);
        if let Some(hit) = &marked {
            hit.painter.set(
                hit.background,
                egui::Shape::rect_filled(hit.rect, 0.0, colours.hovered),
            );
        }
        if let Some(deferred) = pointer.selected {
            let (mut ui, contents) = *deferred;
            let selected = marked.is_none_or(|hit| hit.rect != contents.row.rect);
            contents.paint(&mut ui, selected, &colours);
        }
    }

    /// Returns whether the row under the pointer should use its hover colours.
    fn handle_library_pointer(
        &mut self,
        ctx: &egui::Context,
        pointer: &mut LibraryPointer,
        actions: &mut Vec<LibraryAction>,
    ) -> bool {
        use rawstride::{DragButton, DragFrame, DragRow, FolderDragEvent};
        let Some(mut active) = pointer.active.take() else {
            return false;
        };
        if self.dialog_open() || self.folder_blocked().is_some() {
            return false;
        }
        // The key loop runs after the column. Give Escape priority even on release.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.folder_drag = Some(active);
            return false;
        }
        let (position, button, seconds, dt) = ctx.input(|i| {
            let button = if !i.focused {
                DragButton::Lost
            } else if i.pointer.primary_released() {
                DragButton::Released
            } else if i.pointer.primary_down() {
                DragButton::Held
            } else {
                DragButton::Lost
            };
            (i.pointer.interact_pos(), button, i.time, i.stable_dt)
        });
        let Some(pos) = position else { return false };
        let frame = DragFrame {
            position: (pos.x, pos.y),
            seconds,
            button,
            row: pointer.hit.as_ref().map(|hit| DragRow {
                key: hit.key.clone(),
                name: &hit.name,
                collapsed: hit.collapsed,
            }),
            area: pointer.area.map(|(_, rect, _)| (rect.top(), rect.bottom())),
        };
        #[cfg(windows)]
        let event = active
            .drag
            .frame(frame, FolderKey::source, |source, key| key.target(source));
        #[cfg(not(windows))]
        let event = active
            .drag
            .frame(frame, |_| Err(String::new()), |_, _| Err(String::new()));
        let hover = match &event {
            FolderDragEvent::Pressed | FolderDragEvent::Click(_) => pointer.selected.is_none(),
            FolderDragEvent::Dragging { allowed, .. } => *allowed,
            _ => false,
        };
        match event {
            FolderDragEvent::Idle | FolderDragEvent::Cancelled(None) => {}
            FolderDragEvent::Cancelled(Some(reason)) => self.message = Some(reason),
            FolderDragEvent::Click(_) => actions.push(active.click),
            FolderDragEvent::Pressed => self.folder_drag = Some(active),
            FolderDragEvent::Dragging {
                target,
                allowed,
                line,
                open,
                points_per_second,
            } => {
                let colours = palette(self.settings.shell.theme);

                ctx.set_cursor_icon(if target.is_some() && !allowed {
                    egui::CursorIcon::NotAllowed
                } else {
                    egui::CursorIcon::Grabbing
                });
                if let Some(line) = line {
                    let painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::unique("folder-drag"),
                    ));
                    let screen = ctx.content_rect();
                    let galley = painter.layout(
                        line,
                        egui::TextStyle::Body.resolve(&ctx.global_style()),
                        colours.text,
                        (screen.width() - 12.0).max(1.0),
                    );
                    let rect = egui::Rect::from_min_size(
                        pos + egui::Vec2::splat(MAP_DRAG_PILE_OFFSET),
                        galley.size(),
                    );
                    let rect = egui::Rect::from_min_size(
                        rect.min.min(screen.max - rect.size()).max(screen.min),
                        rect.size(),
                    );
                    painter.rect_filled(rect.expand(4.0), 2.0, colours.panel);
                    painter.galley(rect.min, galley, colours.text);
                }
                if let Some(key) = open {
                    actions.push(match key {
                        FolderKey::Path(path) => LibraryAction::Toggle(path),
                        FolderKey::Catalog(id) => LibraryAction::ToggleCatalogRow(id),
                    });
                }
                active.scroll = pointer.area.filter(|_| points_per_second != 0.0).map(
                    |(section, _, offset)| (section, (offset + points_per_second * dt).max(0.0)),
                );
                self.folder_drag = Some(active);
                ctx.request_repaint();
            }
            #[cfg(windows)]
            FolderDragEvent::Drop { source, target } => self.start_folder_move(ctx, source, target),
            #[cfg(not(windows))]
            FolderDragEvent::Drop { .. } => {}
        }
        hover
    }
}

/// What a right-click on a folder in the Catalog section found, kept while its menu is open.
#[derive(Clone)]
enum CatalogFolderMenu {
    Found(PathBuf),
    /// Gone from its connected disk, under a catalog folder that is found (T663).
    Gone,
    Other,
}

pub(crate) struct CatalogLibraryView<'a> {
    pub(crate) rename_blocked: Option<FolderText<'static>>,
    /// Why Remove from Catalog… on a folder is greyed.
    pub(crate) remove_blocked: Option<String>,
    pub(crate) state: &'a CatalogState,
    pub(crate) mode: LibraryMode,
    pub(crate) switch_held: bool,
    pub(crate) rows: Option<&'a Result<Vec<CatalogRow>, CatalogError>>,
    /// The Collections section's collections and groups, or why they could not be read; no section
    /// without either.
    pub(crate) collections: Option<Result<(&'a [CollectionRow], &'a CollectionTree), &'a str>>,
    /// The new or moved row of Collections to bring into view.
    pub(crate) scroll_to_collection: Option<NumberedRow>,
    pub(crate) expansion: &'a LibraryCatalog,
    pub(crate) scroll_to: Option<&'a CatalogRowId>,
    pub(crate) active_kind: Option<&'a CatalogKind>,
    pub(crate) active_folder: Option<&'a str>,
}

/// The library's Catalog, Collections, Folders, Favourites and Recent sections, each
/// collapsible and in its
/// own scroll area when long. The active tab is highlighted in the catalog and folder trees.
/// `refresh_hover` is the Refresh item's hover text with the key map's key (T280). Every text
/// comes from `library_text.rs`; names and paths are data.
pub(crate) fn draw_library(
    ui: &mut egui::Ui,
    library: &Library,
    shell: &ShellSettings,
    catalog: CatalogLibraryView<'_>,
    refresh_hover: &str,
    (actions, pointer): (&mut Vec<LibraryAction>, &mut LibraryPointer),
    has_focus: &mut bool,
) {
    let height = ui.available_height().max(0.0);
    let colours = palette(shell.theme);
    if catalog.state != &CatalogState::Off {
        draw_library_switch(ui, &catalog, &colours, actions, has_focus);
    }
    let sections = [
        (
            BandSection::Catalog,
            LibrarySection::Catalog,
            LibraryText::Catalog,
            shell.library_catalog,
        ),
        (
            BandSection::Collections,
            LibrarySection::Collections,
            LibraryText::Collections,
            shell.library_collections,
        ),
        (
            BandSection::Folders,
            LibrarySection::Folders,
            LibraryText::Folders,
            shell.library_folders,
        ),
        (
            BandSection::Favourites,
            LibrarySection::Favourites,
            LibraryText::Favourites,
            shell.library_favourites,
        ),
        (
            BandSection::Recent,
            LibrarySection::Recent,
            LibraryText::Recent,
            shell.library_recent,
        ),
    ];
    for (band, section, title, state) in sections {
        let in_catalog = matches!(
            section,
            LibrarySection::Catalog | LibrarySection::Collections
        );
        if in_catalog != (catalog.mode == LibraryMode::Catalog)
            || (section == LibrarySection::Collections && catalog.collections.is_none())
        {
            continue;
        }
        // No plus sign while the file of collections could not be read (K-Q208).
        let items = match catalog.collections {
            Some(Ok(_)) if section == LibrarySection::Collections => {
                &[BandItem::NewCollection, BandItem::NewGroup]
            }
            _ => band_menu(band),
        };
        let result = draw_band_with(
            ui,
            (band, items),
            state,
            library_text(title),
            refresh_hover,
            &colours,
            has_focus,
        );
        if result.toggled {
            actions.push(LibraryAction::ToggleSection(section));
        }
        if let Some(item) = result.item {
            actions.push(match item {
                BandItem::Refresh => LibraryAction::Refresh,
                BandItem::RefreshCatalog => LibraryAction::RefreshCatalog,
                BandItem::ClearRecent => LibraryAction::ClearRecent,
                BandItem::NewCollection => LibraryAction::NewCollection,
                BandItem::NewGroup => LibraryAction::NewGroup,
            });
        }
        if state == ColumnState::Collapsed {
            if section != LibrarySection::Recent {
                ui.add_space(2.0);
            }
            continue;
        }
        *has_focus |= match section {
            LibrarySection::Catalog => pointer.show(
                ui,
                section,
                egui::ScrollArea::both()
                    .id_salt("library-catalog")
                    .max_height(height * TREE_HEIGHT_SHARE)
                    .auto_shrink([false, true]),
                |ui, pointer| draw_catalog_rows(ui, &catalog, &colours, actions, pointer),
            ),
            LibrarySection::Collections => match catalog.collections {
                None => false,
                Some(Err(text)) => {
                    column_note(ui, text);
                    false
                }
                Some(Ok((_, tree))) if tree.is_empty() => {
                    column_note(ui, library_text(LibraryText::NoCollections));
                    false
                }
                Some(Ok((rows, tree))) => pointer.show(
                    ui,
                    section,
                    egui::ScrollArea::both()
                        .id_salt("library-collections")
                        .max_height(height * LIST_HEIGHT_SHARE)
                        .auto_shrink([false, true]),
                    |ui, _| {
                        let rows = tree.visible_rows(rows, &shell.unfolded_groups);
                        draw_collection_rows(ui, rows, &catalog, &colours, actions)
                    },
                ),
            },
            LibrarySection::Folders => pointer.show(
                ui,
                section,
                egui::ScrollArea::both()
                    .id_salt("library-tree")
                    .max_height(height * TREE_HEIGHT_SHARE)
                    .auto_shrink([false, true]),
                |ui, pointer| {
                    draw_tree(
                        ui,
                        library,
                        catalog.active_folder,
                        &colours,
                        catalog.rename_blocked,
                        actions,
                        pointer,
                    )
                },
            ),
            LibrarySection::Favourites | LibrarySection::Recent => {
                let list = if section == LibrarySection::Favourites {
                    &library.favourites
                } else {
                    &library.recent
                };
                draw_folder_list(
                    ui,
                    list,
                    (&library.favourites, catalog.rename_blocked),
                    section,
                    height * LIST_HEIGHT_SHARE,
                    &colours,
                    (actions, pointer),
                )
            }
        };
    }
}

fn draw_library_switch(
    ui: &mut egui::Ui,
    catalog: &CatalogLibraryView<'_>,
    colours: &Palette,
    actions: &mut Vec<LibraryAction>,
    has_focus: &mut bool,
) {
    let enabled = catalog.state == &CatalogState::Open && !catalog.switch_held;
    let hover = if catalog.state == &CatalogState::Opening {
        Some(catalog_opening_hover().to_owned())
    } else {
        catalog_state_text(catalog.state)
    };
    ui.horizontal_wrapped(|ui| {
        for (mode, title) in [
            (LibraryMode::Folders, LibraryText::Folders),
            (LibraryMode::Catalog, LibraryText::Catalog),
        ] {
            let selected = mode == catalog.mode;
            let text = egui::RichText::new(library_text(title)).color(if enabled {
                colours.text
            } else {
                colours.weak_text
            });
            let tab = ui
                .add_enabled_ui(enabled, |ui| ui.selectable_label(selected, text))
                .inner;
            *has_focus |= library_focus_outline(ui, &tab, colours, selected);
            let clicked = tab.clicked();
            if let Some(hover) = &hover {
                tab.on_disabled_hover_text(hover);
            }
            if clicked {
                actions.push(LibraryAction::ShowMode(mode));
            }
        }
    });
}

fn draw_catalog_rows(
    ui: &mut egui::Ui,
    catalog: &CatalogLibraryView<'_>,
    colours: &Palette,
    actions: &mut Vec<LibraryAction>,
    pointer: &mut LibraryPointer,
) -> bool {
    if catalog.state != &CatalogState::Open {
        if let Some(text) = catalog_state_text(catalog.state) {
            ui.label(egui::RichText::new(text).weak());
        }
        return false;
    }
    let rows = match catalog.rows {
        Some(Ok(rows)) => rows,
        Some(Err(error)) => {
            ui.label(egui::RichText::new(catalog_search_error_text(error)).weak());
            return false;
        }
        None => return false,
    };

    ui.spacing_mut().item_spacing.y = 0.0;
    let height = ui.spacing().interact_size.y;
    let triangle_width = ui.spacing().icon_width;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut width = ui.available_width();
    let rows: Vec<_> = catalog
        .expansion
        .visible_rows(rows)
        .into_iter()
        .map(|(depth, row)| {
            let (triangle_x, name_x) = tree_row_layout(depth, TREE_INDENT, triangle_width);
            let row_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            let text_x = icon_and_name_x(name_x, row_rect).1;
            let galley = ui.painter().layout_no_wrap(
                row.text.clone(),
                font.clone(),
                egui::Color32::PLACEHOLDER,
            );
            width = tree_row_width(width, text_x + galley.size().x);
            (row, triangle_x, name_x, galley)
        })
        .collect();

    let mut has_focus = false;
    for (row, triangle_x, name_x, galley) in rows {
        let (_, rect) = ui.allocate_space(egui::vec2(width, height));
        let id = ui.make_persistent_id(("library-catalog", &row.id));
        let folder = matches!(row.id, CatalogRowId::Folder { .. });
        let response = ui.interact(
            rect,
            id,
            if folder {
                pointer.sense()
            } else {
                egui::Sense::click()
            },
        );
        let selected = row.selected(catalog.active_kind, catalog.active_folder);
        if catalog.scroll_to == Some(&row.id) {
            if selected {
                response.scroll_to_me(None);
            }
            actions.push(LibraryAction::ScrolledToCatalog);
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::TreeItem, ui.is_enabled(), selected, &row.text)
        });
        let triangle = row
            .expandable()
            .then(|| tree_triangle(ui, rect, id, triangle_x, triangle_width));
        let whole_row = triangle.as_ref().map_or_else(
            || response.clone(),
            |triangle| response.union(triangle.clone()),
        );
        let action = || match &row.action {
            Some(CatalogRowAction::Catalog(kind)) => LibraryAction::OpenCatalog(kind.clone()),
            Some(CatalogRowAction::Open(path)) => LibraryAction::OpenFromOutside(path.clone()),
            None => LibraryAction::ToggleCatalogRow(row.id.clone()),
        };
        let clicked = if folder {
            pointer.clicked(&response, triangle.as_ref(), || {
                (FolderKey::Catalog(row.id.clone()), action())
            })
        } else {
            response.clicked()
        };
        paint_folder_row(
            ui,
            rect,
            selected,
            pointer.active.is_none() && whole_row.hovered(),
            colours,
        );
        if folder {
            pointer.target(
                ui,
                &whole_row,
                || FolderKey::Catalog(row.id.clone()),
                &row.text,
                row.expandable() && !catalog.expansion.is_open(&row.id),
            );
        }

        let (icon_square, text_x) = icon_and_name_x(rect.left() + name_x, rect);
        let icon = match &row.id {
            CatalogRowId::Folder { .. } => Some(LibraryIcon::Folder),
            CatalogRowId::Disk(_) => Some(row.drive.map_or(LibraryIcon::FixedDrive, icon_of_drive)),
            _ => None,
        };
        let text_y = rect.center().y - galley.size().y / 2.0;
        if triangle.as_ref().is_some_and(egui::Response::clicked) {
            actions.push(LibraryAction::ToggleCatalogRow(row.id.clone()));
        }
        has_focus |= pointer.tree_contents(
            ui,
            TreeContents {
                row: response,
                triangle: triangle.map(|t| (t, catalog.expansion.is_open(&row.id))),
                icon: icon.map(|icon| (icon, icon_square)),
                name: egui::pos2(text_x, text_y),
                galley,
            },
            selected,
            colours,
        );
        if clicked {
            actions.push(action());
        }
        if let CatalogRowId::Folder { volume_key, path } = &row.id
            && (whole_row.secondary_clicked() || whole_row.context_menu_opened())
        {
            // Read the drives once per opening, not on every frame of the popup.
            let key = id.with("connected-folder");
            let menu = if whole_row.secondary_clicked() {
                let menu = match row.id.connected_folder() {
                    Some(folder) => CatalogFolderMenu::Found(folder),
                    None if row.gone_from_disk() => CatalogFolderMenu::Gone,
                    None => CatalogFolderMenu::Other,
                };
                if matches!(menu, CatalogFolderMenu::Gone) && !row.not_found_folder {
                    // It vanished after the rows were made.
                    actions.push(LibraryAction::RefreshCatalog);
                }
                ui.data_mut(|data| data.insert_temp(key, menu.clone()));
                menu
            } else {
                ui.data(|data| data.get_temp(key))
                    .unwrap_or(CatalogFolderMenu::Other)
            };
            if let CatalogFolderMenu::Found(folder) = menu {
                whole_row.context_menu(|ui| {
                    actions.extend(folder_items(ui, &folder, catalog.rename_blocked));
                });
            } else if matches!(menu, CatalogFolderMenu::Gone) {
                whole_row.context_menu(|ui| {
                    let button = egui::Button::new(command_text(Command::RemoveFromCatalog));
                    let item = ui.add_enabled(catalog.remove_blocked.is_none(), button);
                    if item.clicked() {
                        actions.push(LibraryAction::RemoveFolder {
                            volume_key: volume_key.clone(),
                            path: path.clone(),
                        });
                        ui.close();
                    }
                    if let Some(reason) = &catalog.remove_blocked {
                        item.on_disabled_hover_text(reason);
                    }
                });
            } else if row.not_found_root {
                whole_row.context_menu(|ui| {
                    if ui.button(catalog_text(CatalogText::LocateFolder)).clicked() {
                        actions.push(LibraryAction::LocateFolder {
                            volume_key: volume_key.clone(),
                            path: path.clone(),
                        });
                        ui.close();
                    }
                });
            }
            if !whole_row.context_menu_opened() {
                ui.data_mut(|data| data.remove::<CatalogFolderMenu>(key));
            }
        }
        if row.not_connected_disk
            && let CatalogRowId::Disk(volume_key) = &row.id
        {
            whole_row.context_menu(|ui| {
                if ui.button(catalog_text(CatalogText::MoveVolume)).clicked() {
                    actions.push(LibraryAction::MoveVolume {
                        volume_key: volume_key.clone(),
                    });
                    ui.close();
                }
            });
        }
    }
    has_focus
}

/// The rows of the Collections section (ADR 0030 K-Q179), as `draw_catalog_rows` draws the
/// catalog's, without icon; only a group has a triangle, also an empty one. A collection that
/// cannot be opened has a weak row that opens nothing; it can be moved and removed and not edited.
fn draw_collection_rows(
    ui: &mut egui::Ui,
    rows: Vec<(usize, CollectionTreeRow<'_>)>,
    catalog: &CatalogLibraryView<'_>,
    colours: &Palette,
    actions: &mut Vec<LibraryAction>,
) -> bool {
    ui.spacing_mut().item_spacing.y = 0.0;
    let height = ui.spacing().interact_size.y;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let triangle_width = ui.spacing().icon_width;
    let mut width = ui.available_width();
    let row_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let rows: Vec<_> = rows
        .into_iter()
        .map(|(depth, row)| {
            let (triangle_x, name_x) = tree_row_layout(depth, TREE_INDENT, triangle_width);
            // The names stand under those of the catalog's rows without an icon.
            let text_x = icon_and_name_x(name_x, row_rect).1;
            let text = match row {
                CollectionTreeRow::Group { row, .. } => &row.text,
                CollectionTreeRow::Collection(row) => &row.text,
            };
            let galley =
                ui.painter()
                    .layout_no_wrap(text.clone(), font.clone(), egui::Color32::PLACEHOLDER);
            width = tree_row_width(width, text_x + galley.size().x);
            (row, triangle_x, text_x, galley)
        })
        .collect();

    let active_kind = catalog.active_kind;
    if catalog.scroll_to_collection.is_some() {
        actions.push(LibraryAction::ScrolledToCollection);
    }
    let mut has_focus = false;
    for (row, triangle_x, text_x, galley) in rows {
        let (_, rect) = ui.allocate_space(egui::vec2(width, height));
        let text_y = rect.center().y - galley.size().y / 2.0;
        let name = egui::pos2(rect.left() + text_x, text_y);
        let numbered = match row {
            CollectionTreeRow::Group { row, .. } => NumberedRow::Group(row.id),
            CollectionTreeRow::Collection(row) => NumberedRow::Collection(row.id),
        };
        if catalog.scroll_to_collection == Some(numbered) {
            ui.scroll_to_rect(name_in_row(rect, triangle_x, text_x, &galley), None);
        }
        let row = match row {
            CollectionTreeRow::Collection(row) => row,
            CollectionTreeRow::Group { row, unfolded } => {
                let selected = row.selected(active_kind);
                let (response, triangle) =
                    group_row(ui, row, rect, triangle_x, selected, colours, actions);
                has_focus |= response.has_focus() || triangle.has_focus();
                let contents = TreeContents {
                    row: response,
                    triangle: Some((triangle, unfolded)),
                    icon: None,
                    name,
                    galley,
                };
                contents.paint(ui, selected, colours);
                continue;
            }
        };
        let id = ui.make_persistent_id(("library-collections", row.id));
        // As a favourite that is not found: a hover text and no action.
        let sense = if row.kind.is_some() {
            egui::Sense::click()
        } else {
            egui::Sense::CLICK
        };
        let response = ui.interact(rect, id, sense);
        let selected = row.selected(active_kind);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::TreeItem,
                ui.is_enabled() && row.kind.is_some(),
                selected,
                &row.text,
            )
        });
        paint_folder_row(
            ui,
            rect,
            selected,
            row.kind.is_some() && response.hovered(),
            colours,
        );
        let colour = if selected {
            colours.selection_text
        } else if row.kind.is_some() {
            colours.text
        } else {
            colours.weak_text
        };
        ui.painter().galley(name, galley, colour);
        has_focus |= library_focus_outline(ui, &response, colours, selected);
        response.context_menu(|ui| {
            let button = egui::Button::new(library_text(LibraryText::EditCollection));
            let edit = ui.add_enabled(row.kind.is_some(), button);
            if edit.clicked() {
                actions.push(LibraryAction::EditCollection(row.id));
                ui.close();
            }
            edit.on_disabled_hover_text(library_text(LibraryText::CollectionUnavailable));
            if ui.button(library_text(LibraryText::MoveToGroup)).clicked() {
                actions.push(LibraryAction::MoveToGroup(row.id.into()));
                ui.close();
            }
            if ui
                .button(library_text(LibraryText::RemoveCollection))
                .clicked()
            {
                actions.push(LibraryAction::RemoveCollection(row.id));
                ui.close();
            }
        });
        if let Some(kind) = &row.kind {
            if response.clicked() {
                actions.push(LibraryAction::OpenCatalog(kind.clone()));
            }
        } else {
            response.on_hover_text(library_text(LibraryText::CollectionUnavailable));
        }
    }
    has_focus
}

/// The part of a row from its triangle to the end of its name: a deep row is wider than what is
/// seen of it.
fn name_in_row(
    rect: egui::Rect,
    triangle_x: f32,
    text_x: f32,
    galley: &egui::Galley,
) -> egui::Rect {
    let x = rect.left() + triangle_x..=rect.left() + text_x + galley.size().x;
    egui::Rect::from_x_y_ranges(x, rect.y_range())
}

/// The row of a group of collections without its contents, and its triangle. A click on the
/// triangle folds and unfolds; one on the rest of the row opens the group.
fn group_row(
    ui: &mut egui::Ui,
    row: &GroupRow,
    rect: egui::Rect,
    triangle_x: f32,
    selected: bool,
    colours: &Palette,
    actions: &mut Vec<LibraryAction>,
) -> (egui::Response, egui::Response) {
    let id = ui.make_persistent_id(("library-collection-groups", row.id));
    let response = ui.interact(rect, id, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::TreeItem, ui.is_enabled(), selected, &row.text)
    });
    let triangle = tree_triangle(ui, rect, id, triangle_x, ui.spacing().icon_width);
    let hovered = response.hovered() || triangle.hovered();
    paint_folder_row(ui, rect, selected, hovered, colours);
    if triangle.clicked() {
        actions.push(LibraryAction::ToggleGroup(row.id));
    }
    if response.clicked() {
        actions.push(LibraryAction::OpenGroup(row.id));
    }
    response.union(triangle.clone()).context_menu(|ui| {
        if ui.button(library_text(LibraryText::RenameGroup)).clicked() {
            actions.push(LibraryAction::RenameGroup(row.id));
            ui.close();
        }
        if ui.button(library_text(LibraryText::MoveToGroup)).clicked() {
            actions.push(LibraryAction::MoveToGroup(row.id.into()));
            ui.close();
        }
        if ui.button(library_text(LibraryText::RemoveGroup)).clicked() {
            actions.push(LibraryAction::RemoveGroup(row.id));
            ui.close();
        }
    });
    (response, triangle)
}

pub(crate) fn tree_row_layout(depth: usize, indent: f32, triangle_width: f32) -> (f32, f32) {
    let triangle_x = depth as f32 * indent;
    (triangle_x, triangle_x + triangle_width)
}

pub(crate) fn tree_row_width(column_width: f32, widest_row: f32) -> f32 {
    column_width.max(widest_row)
}

/// The square of the icon whose left is at `left` in the library row `row`, and the x of the name
/// after it.
pub(crate) fn icon_and_name_x(left: f32, row: egui::Rect) -> (egui::Rect, f32) {
    let side = row.height() - 4.0;
    let square = egui::Rect::from_min_size(
        egui::pos2(left, row.center().y - side / 2.0),
        egui::Vec2::splat(side),
    );
    (square, square.right() + ICON_GAP)
}

fn paint_folder_row(
    ui: &egui::Ui,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
    colours: &Palette,
) {
    if selected {
        ui.painter().rect_filled(rect, 0.0, colours.selection);
    } else if hovered {
        ui.painter().rect_filled(rect, 0.0, colours.hovered);
    }
}

fn tree_triangle(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    row_id: egui::Id,
    triangle_x: f32,
    triangle_width: f32,
) -> egui::Response {
    let triangle_rect = egui::Rect::from_min_size(
        egui::pos2(
            rect.left() + triangle_x,
            rect.center().y - triangle_width / 2.0,
        ),
        egui::Vec2::splat(triangle_width),
    );
    ui.interact(triangle_rect, row_id.with("triangle"), egui::Sense::click())
}

fn paint_tree_triangle(
    ui: &mut egui::Ui,
    triangle: &egui::Response,
    expanded: bool,
    selected: bool,
    colours: &Palette,
) {
    let openness = if expanded { 1.0 } else { 0.0 };
    let original_style = selected.then(|| {
        let original = ui.style().clone();
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            state.fg_stroke.color = colours.selection_text;
        }
        original
    });
    egui::collapsing_header::paint_default_icon(ui, openness, triangle);
    if let Some(style) = original_style {
        ui.set_style(style);
    }
    triangle.widget_info(|| {
        let state = if expanded {
            ColumnState::Open
        } else {
            ColumnState::Collapsed
        };
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            library_text(band_symbol(state)),
        )
    });
}

/// The folder tree's rows (U4-Q2, U17-Q3), each with its folder's or drive's icon before the name
/// (U19-Q8). A drive without a disk has a dimmed icon and no click action, and a failed expand is
/// one greyed line without an icon.
fn draw_tree(
    ui: &mut egui::Ui,
    library: &Library,
    active: Option<&str>,
    colours: &Palette,
    rename_blocked: Option<FolderText<'static>>,
    actions: &mut Vec<LibraryAction>,
    pointer: &mut LibraryPointer,
) -> bool {
    ui.spacing_mut().item_spacing.y = 0.0;
    let height = ui.spacing().interact_size.y;
    let triangle_width = ui.spacing().icon_width;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut width = ui.available_width();
    let rows: Vec<_> = library
        .tree
        .visible_rows()
        .into_iter()
        .map(|row| {
            let (triangle_x, name_x) = tree_row_layout(row.depth, TREE_INDENT, triangle_width);
            let text = match &row.kind {
                TreeRowKind::Folder(node) => node.text.as_str(),
                TreeRowKind::Failed(reason) => reason,
            };
            let galley = ui.painter().layout_no_wrap(
                text.to_owned(),
                font.clone(),
                egui::Color32::PLACEHOLDER,
            );
            let text_x = match &row.kind {
                TreeRowKind::Folder(_) => {
                    let row_rect =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                    icon_and_name_x(name_x, row_rect).1
                }
                TreeRowKind::Failed(_) => name_x,
            };
            width = tree_row_width(width, text_x + galley.size().x);
            (row.kind, triangle_x, name_x, galley)
        })
        .collect();

    let mut has_focus = false;
    for (kind, triangle_x, name_x, galley) in rows {
        let (_, rect) = ui.allocate_space(egui::vec2(width, height));
        let text_y = rect.center().y - galley.size().y / 2.0;
        let left = rect.left() + name_x;
        let TreeRowKind::Folder(node) = kind else {
            ui.painter()
                .galley(egui::pos2(left, text_y), galley, colours.weak_text);
            continue;
        };
        let (icon_square, text_x) = icon_and_name_x(left, rect);
        let name_pos = egui::pos2(text_x, text_y);
        let icon = node.drive.map_or(LibraryIcon::Folder, icon_of_drive);

        // Salted as the lists' rows are, so the same folder in a list is another row.
        let id = ui.make_persistent_id(("library-tree", &node.path));
        let sense = if node.expandable && node.drive.is_none() {
            pointer.sense()
        } else if node.expandable {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let row = ui.interact(rect, id, sense);
        let selected = node.expandable && active.is_some_and(|key| node.is_folder(key));
        row.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::TreeItem,
                ui.is_enabled() && node.expandable,
                selected,
                &node.text,
            )
        });
        if !node.expandable {
            let icon_colour = icon_colour(icon, true, selected, colours);
            pointer.target(
                ui,
                &row,
                || FolderKey::Path(node.path.clone()),
                &node.text,
                false,
            );
            ui.painter()
                .extend(icon_shapes(icon, icon_square, icon_colour));
            ui.painter().galley(name_pos, galley, colours.weak_text);
            continue;
        }

        let triangle = tree_triangle(ui, rect, id, triangle_x, triangle_width);
        let whole_row = row.union(triangle.clone());
        let clicked = if node.drive.is_none() {
            pointer.clicked(&row, Some(&triangle), || {
                (
                    FolderKey::Path(node.path.clone()),
                    LibraryAction::Open(node.path.clone()),
                )
            })
        } else {
            row.clicked()
        };
        paint_folder_row(
            ui,
            rect,
            selected,
            pointer.active.is_none() && whole_row.hovered(),
            colours,
        );
        pointer.target(
            ui,
            &whole_row,
            || FolderKey::Path(node.path.clone()),
            &node.text,
            !node.expanded,
        );
        if triangle.clicked() {
            actions.push(LibraryAction::Toggle(node.path.clone()));
        }
        has_focus |= pointer.tree_contents(
            ui,
            TreeContents {
                row,
                triangle: Some((triangle, node.expanded)),
                icon: Some((icon, icon_square)),
                name: name_pos,
                galley,
            },
            selected,
            colours,
        );
        if clicked {
            actions.push(LibraryAction::Open(node.path.clone()));
        }
        whole_row.context_menu(|ui| {
            if node.drive.is_none() {
                actions.extend(folder_items(ui, &node.path, rename_blocked));
            }
            if ui
                .button(library_text(LibraryText::AddToFavourites))
                .clicked()
            {
                actions.push(LibraryAction::AddFavourite(node.path.clone()));
                ui.close();
            }
        });
    }
    has_focus
}

pub(crate) fn can_add_recent_to_favourites(exists: bool, is_favourite: bool) -> bool {
    exists && !is_favourite
}

pub(crate) fn draw_folder_target(
    ui: &mut egui::Ui,
    target: &rawstride::FolderTarget,
    selected: bool,
    colours: &Palette,
) -> egui::Response {
    let entry = &target.entry;
    let allowed = target.allowed();
    let (_, rect) = ui.allocate_space(egui::vec2(
        ui.available_width(),
        ui.spacing().interact_size.y,
    ));
    let id = ui.make_persistent_id(("folder-target", &entry.path));
    let sense = if allowed {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let item = ui.interact(rect, id, sense);
    item.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::ListItem,
            ui.is_enabled() && allowed,
            selected,
            &entry.name,
        )
    });
    paint_folder_row(ui, rect, selected, allowed && item.hovered(), colours);
    let (square, name_x) = icon_and_name_x(rect.left() + 4.0, rect);
    let icon = LibraryIcon::Folder;
    ui.painter().extend(icon_shapes(
        icon,
        square,
        icon_colour(icon, !allowed, selected, colours),
    ));
    let mut label_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id.with("name"))
            .max_rect(rect.with_min_x(name_x.min(rect.right())))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let (pos, galley, _) = egui::Label::new(entry.name.as_str())
        .truncate()
        .selectable(false)
        .sense(egui::Sense::hover())
        .layout_in_ui(&mut label_ui);
    let colour = if selected {
        colours.selection_text
    } else if allowed {
        colours.text
    } else {
        colours.weak_text
    };
    ui.painter().galley(pos, galley, colour);
    library_focus_outline(ui, &item, colours, selected);
    if let Some(reason) = &target.reason {
        ui.colored_label(ui.visuals().error_fg_color, reason);
    }
    if entry.exists {
        item.on_hover_text(entry.path.display().to_string())
    } else {
        item.on_hover_text(library_text(LibraryText::FolderNotFound))
    }
}

/// The catalog's disks and folders for a rule of a collection (ADR 0030 K-Q180), under each other
/// as in the library's Catalog section; each can be chosen, also on a disk not connected. False
/// when there is none.
pub(crate) fn draw_rule_folders(
    ui: &mut egui::Ui,
    rows: &[CatalogRow],
    list: &mut RuleFolders,
    colours: &Palette,
) -> bool {
    let rows: Vec<_> = list
        .expansion
        .visible_rows(rows)
        .into_iter()
        .filter(|(_, row)| row.id.rule_place().is_some())
        .map(|(depth, row)| ChoiceRow {
            id: row.id.clone(),
            depth,
            text: &row.text,
            unfolded: row.expandable().then(|| list.expansion.is_open(&row.id)),
            icon: Some(match &row.id {
                CatalogRowId::Disk(_) => row.drive.map_or(LibraryIcon::FixedDrive, icon_of_drive),
                _ => LibraryIcon::Folder,
            }),
        })
        .collect();
    let any = !rows.is_empty();
    let (toggled, _) = draw_choice_rows(
        ui,
        "rule-folder",
        rows,
        &mut list.selected,
        &mut list.reveal,
        colours,
    );
    if let Some(id) = toggled {
        list.expansion.toggle(id);
    }
    any
}

/// The groups for the field Group of a window (ADR 0030 K-Q228) or for Move to Group…, as
/// `draw_rule_folders`: Top Level first, then the groups by name, without their numbers. Only a
/// group that holds groups has a triangle. True when a row was clicked, also the selected one.
pub(crate) fn draw_group_list(
    ui: &mut egui::Ui,
    (groups, tree): (&SmartCollections, &CollectionTree),
    list: &mut GroupList,
    colours: &Palette,
) -> bool {
    let holding: HashSet<_> = groups
        .groups()
        .iter()
        .filter_map(|group| group.place())
        .collect();
    let top = ChoiceRow {
        id: None,
        depth: 0,
        text: collection_text(CollectionText::TopLevel),
        unfolded: None,
        icon: None,
    };
    // Without the collections' rows the tree gives the groups alone.
    let rows = tree
        .visible_rows(&[], &list.unfolded)
        .into_iter()
        .filter_map(|(depth, row)| match row {
            CollectionTreeRow::Group { row, unfolded } => Some(ChoiceRow {
                id: Some(row.id),
                depth,
                text: &row.name,
                unfolded: holding.contains(&row.id).then_some(unfolded),
                icon: None,
            }),
            CollectionTreeRow::Collection(_) => None,
        });
    let rows = std::iter::once(top).chain(rows).collect();
    let mut selected = Some(list.selected);
    let (toggled, clicked) = draw_choice_rows(
        ui,
        "collection-group",
        rows,
        &mut selected,
        &mut list.reveal,
        colours,
    );
    list.selected = selected.flatten();
    if let Some(Some(id)) = toggled
        && !list.unfolded.remove(&id)
    {
        list.unfolded.insert(id);
    }
    clicked
}

/// A row of a folding list in which one is chosen.
struct ChoiceRow<'a, Id> {
    id: Id,
    depth: usize,
    text: &'a str,
    /// Whether it is unfolded, for a row with a triangle.
    unfolded: Option<bool>,
    icon: Option<LibraryIcon>,
}

/// The rows of a folding list; a click selects. Gives the row whose triangle was clicked, and
/// whether a row was clicked, also the selected one. With `reveal` the selected row, or the first
/// one, is scrolled to and given the keyboard.
fn draw_choice_rows<Id: Clone + PartialEq + std::fmt::Debug + std::hash::Hash>(
    ui: &mut egui::Ui,
    salt: &str,
    rows: Vec<ChoiceRow<'_, Id>>,
    chosen: &mut Option<Id>,
    reveal_chosen: &mut bool,
    colours: &Palette,
) -> (Option<Id>, bool) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let height = ui.spacing().interact_size.y;
    let triangle_width = ui.spacing().icon_width;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut width = ui.available_width();
    let rows: Vec<_> = rows
        .into_iter()
        .map(|row| {
            let (triangle_x, name_x) = tree_row_layout(row.depth, TREE_INDENT, triangle_width);
            let row_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            let text_x = icon_and_name_x(name_x, row_rect).1;
            let galley = ui.painter().layout_no_wrap(
                row.text.to_owned(),
                font.clone(),
                egui::Color32::PLACEHOLDER,
            );
            width = tree_row_width(width, text_x + galley.size().x);
            (row, triangle_x, name_x, galley)
        })
        .collect();
    // A floating area's first frame only measures it.
    let reveal = *reveal_chosen && !ui.is_sizing_pass();
    let mut toggled = None;
    let mut clicked = false;
    for (index, (row, triangle_x, name_x, galley)) in rows.into_iter().enumerate() {
        let (_, rect) = ui.allocate_space(egui::vec2(width, height));
        let id = ui.make_persistent_id((salt, &row.id));
        let response = ui.interact(rect, id, egui::Sense::click());
        if response.clicked() {
            *chosen = Some(row.id.clone());
            clicked = true;
        }
        let selected = chosen.as_ref() == Some(&row.id);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::TreeItem, ui.is_enabled(), selected, row.text)
        });
        let (icon_square, text_x) = icon_and_name_x(rect.left() + name_x, rect);
        let seen = name_in_row(rect, triangle_x, text_x - rect.left(), &galley);
        if reveal && (selected || (index == 0 && chosen.is_none())) {
            response.request_focus();
            ui.scroll_to_rect(seen, Some(egui::Align::Center));
        } else if response.gained_focus() {
            ui.scroll_to_rect(seen, None);
        }
        let triangle = row.unfolded.map(|unfolded| {
            (
                tree_triangle(ui, rect, id, triangle_x, triangle_width),
                unfolded,
            )
        });
        let triangle_response = triangle.as_ref().map(|(triangle, _)| triangle);
        if triangle_response.is_some_and(egui::Response::clicked) {
            toggled = Some(row.id.clone());
        }
        let hovered = response.hovered() || triangle_response.is_some_and(egui::Response::hovered);
        paint_folder_row(ui, rect, selected, hovered, colours);
        let text_y = rect.center().y - galley.size().y / 2.0;
        TreeContents {
            row: response,
            triangle,
            icon: row.icon.map(|icon| (icon, icon_square)),
            name: egui::pos2(text_x, text_y),
            galley,
        }
        .paint(ui, selected, colours);
    }
    if reveal {
        *reveal_chosen = false;
    }
    (toggled, clicked)
}

/// The favourites or the recent folders (U4-Q3, U4-Q4): each by a folder's icon (U19-Q8) and its
/// name with the full path as hover text; one that no longer exists is greyed, its icon dimmed,
/// with "Folder not found" and cannot be opened.
/// The right-click menu removes a favourite or offers to add a recent folder and clear the list.
fn draw_folder_list(
    ui: &mut egui::Ui,
    list: &FolderList,
    (favourite_list, rename_blocked): (&FolderList, Option<FolderText<'static>>),
    section: LibrarySection,
    max_height: f32,
    colours: &Palette,
    (actions, pointer): (&mut Vec<LibraryAction>, &mut LibraryPointer),
) -> bool {
    let favourites = section == LibrarySection::Favourites;
    if list.is_empty() {
        let empty = if favourites {
            LibraryText::NoFavourites
        } else {
            LibraryText::NoRecent
        };
        column_note(ui, library_text(empty));
        return false;
    }
    let salt = if favourites {
        "library-favourites-list"
    } else {
        "library-recent-list"
    };
    pointer.show(
        ui,
        section,
        egui::ScrollArea::vertical()
            .id_salt(salt)
            .max_height(max_height)
            .auto_shrink([false, true]),
        |ui, pointer| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
            let mut has_focus = false;
            for entry in list.entries() {
                let (_, rect) = ui.allocate_space(size);
                // Every scroll area's content has the same id scope, so the list's salt keeps a
                // folder in both Favourites and Recent (or the tree) two rows (T361 hand check).
                let id = ui.make_persistent_id((salt, &entry.path));
                // A missing entry retains its context menu but has no primary action.
                let sense = if entry.exists {
                    egui::Sense::click()
                } else {
                    egui::Sense::CLICK
                };
                let item = ui.interact(rect, id, sense);
                item.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::ListItem,
                        ui.is_enabled() && entry.exists,
                        false,
                        &entry.name,
                    )
                });
                pointer.target(
                    ui,
                    &item,
                    || FolderKey::Path(entry.path.clone()),
                    &entry.name,
                    false,
                );
                paint_folder_row(
                    ui,
                    rect,
                    false,
                    pointer.active.is_none() && entry.exists && item.hovered(),
                    colours,
                );
                let (icon_square, name_x) = icon_and_name_x(rect.left() + 4.0, rect);
                let icon_colour = icon_colour(LibraryIcon::Folder, !entry.exists, false, colours);
                ui.painter()
                    .extend(icon_shapes(LibraryIcon::Folder, icon_square, icon_colour));

                let name_rect = rect.with_min_x(name_x.min(rect.right()));
                let mut label_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(id.with("name"))
                        .max_rect(name_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let (pos, galley, _) = egui::Label::new(entry.name.as_str())
                    .truncate()
                    .selectable(false)
                    .sense(egui::Sense::hover())
                    .layout_in_ui(&mut label_ui);
                let text_colour = if entry.exists {
                    colours.text
                } else {
                    colours.weak_text
                };
                ui.painter().galley(pos, galley, text_colour);

                has_focus |= library_focus_outline(ui, &item, colours, false);
                let item = if entry.exists {
                    item.on_hover_text(entry.path.display().to_string())
                } else {
                    item.on_hover_text(library_text(LibraryText::FolderNotFound))
                };
                if entry.exists && item.clicked() {
                    actions.push(LibraryAction::Open(entry.path.clone()));
                }
                item.context_menu(|ui| {
                    let reason = if entry.exists {
                        rename_blocked
                    } else {
                        Some(FolderText::Missing)
                    };
                    actions.extend(folder_items(ui, &entry.path, reason));
                    if !favourites
                        && ui
                            .add_enabled(
                                can_add_recent_to_favourites(
                                    entry.exists,
                                    favourite_list.contains(&entry.path),
                                ),
                                egui::Button::new(library_text(LibraryText::AddToFavourites)),
                            )
                            .clicked()
                    {
                        actions.push(LibraryAction::AddFavourite(entry.path.clone()));
                        ui.close();
                    }
                    let (text, action) = if favourites {
                        (
                            LibraryText::RemoveFromFavourites,
                            LibraryAction::RemoveFavourite(entry.path.clone()),
                        )
                    } else {
                        (LibraryText::ClearRecent, LibraryAction::ClearRecent)
                    };
                    if ui.button(library_text(text)).clicked() {
                        actions.push(action);
                        ui.close();
                    }
                });
            }
            has_focus
        },
    )
}
