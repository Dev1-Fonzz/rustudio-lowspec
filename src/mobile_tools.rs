//! Touch "Tools dock": every desktop command that has no dedicated button on
//! the phone UI, as a strip of icon tiles that scrolls left and right, grouped
//! by category (Build, View, Test, Panels, Script/UI, Export, Project). It sits
//! under the top bars and can be collapsed to one small chip. Each tile runs the same action id the desktop
//! menu and ribbon use (`Editor::ui_action`), so behaviour stays identical.
//!
//! To add a tool: append `(action id, tabler icon name, short label)` to the
//! right category in `TOOLS`. Labels are plain ASCII (no emoji).

use egui::{Align2, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Vec2};
use rustudio_engine::theme;

use crate::android_bridge::{self, HapticKind};
use crate::app::Editor;

type Tool = (&'static str, &'static str, &'static str);

const TOOLS: &[(&str, &[Tool])] = &[
    ("Build", &[
        ("terrain_editor", "mountain", "Terrain"),
        ("weld", "link-plus", "Weld"),
        ("show_welds", "link", "Show Welds"),
        ("constraint", "link", "Constraint"),
        ("attachment", "circle-dot", "Attachment"),
        ("align", "layout-align-center", "Align"),
        ("pivot", "focus-centered", "Pivot"),
        ("pivot_reset", "restore", "Reset Pivot"),
        ("group_folder", "folder-plus", "Group Folder"),
        ("select_all", "select-all", "Select All"),
        ("lock_tool", "lock", "Lock Tool"),
        ("paste_original", "clipboard", "Paste Origin"),
        ("find_in_place", "search", "Find"),
        ("insert_object", "plus", "Insert Object"),
        ("material_manager", "palette", "Materials"),
        ("collision_groups", "users-group", "Collision"),
        ("tag_editor", "tag", "Tags"),
        ("path_editor", "vector-bezier", "Path2D"),
    ]),
    ("View", &[
        ("show_grid", "grid-dots", "Grid"),
        ("grid_2", "grid-4x4", "Snap 2"),
        ("grid_4", "grid-4x4", "Snap 4"),
        ("grid_16", "grid-4x4", "Snap 16"),
        ("wireframe", "box-model", "Wireframe"),
        ("show_light_guides", "bulb", "Light Guides"),
        ("wind_direction", "wind", "Wind"),
        ("show_part_comments", "message", "Comments"),
        ("full_screen", "maximize", "Fullscreen"),
        ("zoom_in", "zoom-in", "Zoom In"),
        ("zoom_out", "zoom-out", "Zoom Out"),
        ("zoom_reset", "zoom-reset", "Reset Zoom"),
        ("force_visualization", "arrows-diagonal", "Forces"),
        ("draw_constraints_on_top", "stack-2", "Joints On Top"),
        ("show_status_bar", "layout-bottombar", "Status Bar"),
        ("show_ui", "app-window", "Show UI"),
        ("show_core_ui", "layout-dashboard", "Core UI"),
        ("texture_viewer", "photo-search", "Textures"),
    ]),
    ("Test", &[
        ("run", "player-play", "Run"),
        ("stop", "player-stop", "Stop"),
        ("test_here", "map-pin", "Test Here"),
        ("server_clients", "server", "Server+Clients"),
        ("toggle_client_server", "switch-horizontal", "Client/Server"),
        ("player_emulator", "user", "Player Emu"),
        ("event_emulator", "bolt", "Event Emu"),
        ("controller_emulator", "device-gamepad-2", "Controller"),
        ("screenshot", "camera", "Screenshot"),
        ("mute", "volume-off", "Mute"),
        ("add_clients", "user-plus", "Add Clients"),
        ("microprofiler", "activity", "MicroProfiler"),
        ("audio_discovery", "music", "Sounds"),
    ]),
    ("Panels", &[
        ("panel_explorer", "list-tree", "Explorer"),
        ("panel_properties", "list-details", "Properties"),
        ("panel_output", "terminal", "Output"),
        ("panel_assistant", "sparkles", "AI"),
        ("toolbox", "tools", "Toolbox"),
        ("asset_manager", "folders", "Assets"),
        ("object_browser", "packages", "Objects"),
        ("command_bar", "terminal-2", "Command"),
        ("panel_bytecode", "binary", "Bytecode"),
        ("localization_tools", "language", "Localize"),
        ("view_selector", "eye", "View Select"),
        ("dock_all", "layout-sidebar", "Dock All"),
    ]),
    ("Script/UI", &[
        ("script", "file-code", "Script"),
        ("clip_editor", "movie", "Clip Editor"),
        ("bee_animate", "movie", "Clip Editor+"),
        ("nine_slice_editor", "border-all", "9-Slice"),
        ("style_editor", "brush", "Style"),
        ("ui_frame", "square", "Frame"),
        ("ui_label", "typography", "Label"),
        ("ui_input", "forms", "Input"),
        ("gui", "app-window", "GUI"),
        ("character", "user-plus", "Character"),
        ("avatar_setup", "accessible", "Avatar"),
        ("virtual_keyboard", "keyboard", "Keyboard"),
    ]),
    ("Export", &[
        ("save_model_file", "file-export", "Save Model"),
        ("import_model", "file-import", "Import File"),
        ("import_3d", "download", "Import 3D"),
        ("export_obj", "file-export", "Export OBJ"),
        ("export_gltf", "file-export", "Export glTF"),
        ("export_bundle", "file-zip", "Export ZIP"),
        ("export_project", "folder-down", "Project Folder"),
        ("open_folder", "folder-open", "Open Folder"),
        ("file_sync", "refresh", "File Sync"),
    ]),
    ("Project", &[
        ("version_history", "history", "History"),
        ("drafts", "file-description", "Drafts"),
        ("auto_saves", "device-floppy", "Auto Saves"),
        ("project_settings", "settings", "Settings"),
        ("live_collaborators", "users", "Collaborators"),
        ("invite_collaborators", "user-plus", "Invite"),
        ("manage_addons", "puzzle", "Addons"),
        ("customize_shortcuts", "keyboard", "Shortcuts"),
        ("customize_theme", "palette", "Theme"),
        ("beta_features", "flask", "Beta"),
        ("documentation", "book", "Docs"),
        ("tutorials", "school", "Tutorials"),
        ("logs_folder", "folder", "Logs"),
        ("debug_logging", "bug", "Debug Log"),
        ("about", "info-circle", "About"),
    ]),
];

const TILE_W: f32 = 56.0;
const TILE_H: f32 = 50.0;

impl Editor {
    /// Draws the dock (or its collapsed chip). `portrait` moves it below the
    /// second top row.
    pub(crate) fn mobile_tools_dock(&mut self, ctx: &egui::Context, screen: Rect, insets: [f32; 4], portrait: bool) {
        let top = screen.min.y + insets[1].max(6.0) + if portrait { 104.0 } else { 56.0 };
        let left = screen.min.x + insets[0].max(8.0);
        // Leave the right-hand panel strip free.
        let right_reserved = 74.0;
        let w = (screen.width() - insets[0].max(8.0) - insets[2].max(8.0) - right_reserved).max(220.0);
        let mut run: Option<&'static str> = None;
        let mut toggle = false;

        egui::Area::new(egui::Id::new("mobile_tools_dock"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(left, top))
            .show(ctx, |ui| {
                if !self.mobile_ui.tools_open {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(74.0, 28.0), Sense::click());
                    ui.painter().rect_filled(r, CornerRadius::same(14), super::mobile_ui::glass_ink(16));
                    rustudio_engine::ti::paint(
                        ui.painter(),
                        Rect::from_center_size(Pos2::new(r.min.x + 16.0, r.center().y), Vec2::splat(14.0)),
                        "apps",
                        theme::text(),
                    );
                    ui.painter().text(
                        Pos2::new(r.min.x + 28.0, r.center().y),
                        Align2::LEFT_CENTER,
                        "Tools",
                        FontId::proportional(12.0),
                        theme::text(),
                    );
                    if resp.clicked() {
                        toggle = true;
                    }
                    return;
                }
                super::mobile_ui::glass_frame_pub(Margin::symmetric(6, 4), 14, 0.86).show(ui, |ui| {
                    ui.set_width(w);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // Collapse handle, always visible at the left.
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(26.0, TILE_H), Sense::click());
                        ui.painter().rect_filled(r, CornerRadius::same(9), super::mobile_ui::glass_ink(14));
                        rustudio_engine::ti::paint(
                            ui.painter(),
                            Rect::from_center_size(r.center(), Vec2::splat(14.0)),
                            "chevron-up",
                            theme::text(),
                        );
                        if resp.clicked() {
                            toggle = true;
                        }
                        egui::ScrollArea::horizontal()
                            .id_salt("mobile_tools_dock_scroll")
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    for (cat, tools) in TOOLS {
                                        // Category label chip.
                                        let font = FontId::proportional(10.5);
                                        let g = ui.painter().layout_no_wrap(cat.to_uppercase(), font.clone(), theme::text_dim());
                                        let cw = g.size().x + 14.0;
                                        let (cr, _) = ui.allocate_exact_size(Vec2::new(cw, TILE_H), Sense::hover());
                                        ui.painter().text(cr.center(), Align2::CENTER_CENTER, cat.to_uppercase(), font, theme::text_dim());
                                        for (id, icon, label) in tools.iter() {
                                            let (r, resp) = ui.allocate_exact_size(Vec2::new(TILE_W, TILE_H), Sense::click());
                                            // Off-screen tiles cost nothing: no state lookup, no text layout.
                                            if !ui.is_rect_visible(r) {
                                                continue;
                                            }
                                            let (enabled, active) = self.action_state(id);
                                            let on = active == Some(true);
                                            let fill = if on {
                                                theme::accent()
                                            } else if !enabled {
                                                super::mobile_ui::glass_ink(6)
                                            } else if resp.is_pointer_button_down_on() {
                                                super::mobile_ui::glass_ink(30)
                                            } else {
                                                super::mobile_ui::glass_ink(11)
                                            };
                                            let ink = if on {
                                                theme::text_on(theme::accent())
                                            } else if enabled {
                                                theme::text()
                                            } else {
                                                theme::text_dim()
                                            };
                                            let p = ui.painter();
                                            p.rect_filled(r, CornerRadius::same(9), fill);
                                            let ic = Rect::from_center_size(Pos2::new(r.center().x, r.min.y + 17.0), Vec2::splat(20.0));
                                            rustudio_engine::ti::paint(p, ic, icon, ink);
                                            let font = FontId::proportional(9.5);
                                            let mut text = label.to_string();
                                            while text.len() > 3
                                                && p.layout_no_wrap(text.clone(), font.clone(), ink).size().x > TILE_W - 4.0
                                            {
                                                text.pop();
                                            }
                                            p.text(Pos2::new(r.center().x, r.max.y - 9.0), Align2::CENTER_CENTER, text, font, ink);
                                            if enabled && resp.clicked() {
                                                run = Some(id);
                                            }
                                        }
                                    }
                                });
                            });
                    });
                });
            });

        if toggle {
            self.mobile_ui.tools_open = !self.mobile_ui.tools_open;
            android_bridge::haptic(HapticKind::Tick);
        }
        if let Some(id) = run {
            android_bridge::haptic(HapticKind::Click);
            self.ui_action(ctx, id);
        }
    }
}
