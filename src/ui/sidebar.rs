//! 左侧工作区列表。支持右键菜单与拖拽排序。

use eframe::egui;

use crate::app::App;
use crate::model::Workspace;
use crate::theme;

#[derive(Clone, Copy)]
struct WorkspaceDrag(usize);

enum WorkspaceAction {
    Switch(usize),
    Rename(usize),
    Duplicate(usize),
    Delete(usize),
    MoveUp(usize),
    MoveDown(usize),
    New,
    Drop { from: usize, to: usize },
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let mut actions = Vec::new();
    egui::Panel::left("workspaces")
        .exact_size(220.0)
        .resizable(false)
        .show_separator_line(true)
        .frame(egui::Frame::NONE.fill(theme::SURFACE))
        .show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(format!("工作区 ({})", app.workspaces.len()))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
            });
            ui.add_space(4.0);

            let footer_height = 36.0;
            let list_height = (ui.available_height() - footer_height).max(0.0);
            let workspaces = &app.workspaces;
            let active = app.active_workspace;
            egui::ScrollArea::vertical()
                .max_height(list_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    for (index, _workspace) in workspaces.iter().enumerate() {
                        workspace_row(ui, workspaces, active, index, &mut actions);
                    }
                    tail_drop_zone(ui, workspaces.len(), &mut actions);
                });

            new_workspace_row(ui, &mut actions);
        });
    apply_actions(app, actions);
}

fn workspace_row(
    ui: &mut egui::Ui,
    workspaces: &[Workspace],
    active: usize,
    index: usize,
    actions: &mut Vec<WorkspaceAction>,
) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 32.0),
        egui::Sense::click_and_drag(),
    );
    if !ui.is_rect_visible(rect) {
        return;
    }
    let selected = active == index;
    let workspace = &workspaces[index];
    let enabled = workspace
        .messages
        .iter()
        .filter(|message| message.enabled)
        .count();

    if response.clicked()
        || (response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
    {
        actions.push(WorkspaceAction::Switch(index));
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &workspace.name)
    });
    response.context_menu(|ui| {
        ui.set_min_width(96.0);
        if ui.button("重命名").clicked() {
            actions.push(WorkspaceAction::Rename(index));
            ui.close();
        }
        if ui.button("复制").clicked() {
            actions.push(WorkspaceAction::Duplicate(index));
            ui.close();
        }
        if ui.button("删除").clicked() {
            actions.push(WorkspaceAction::Delete(index));
            ui.close();
        }
        if ui
            .add_enabled(index > 0, egui::Button::new("上移"))
            .clicked()
        {
            actions.push(WorkspaceAction::MoveUp(index));
            ui.close();
        }
        if ui
            .add_enabled(index + 1 < workspaces.len(), egui::Button::new("下移"))
            .clicked()
        {
            actions.push(WorkspaceAction::MoveDown(index));
            ui.close();
        }
    });

    response.dnd_set_drag_payload(WorkspaceDrag(index));
    let insertion = response.dnd_hover_payload::<WorkspaceDrag>().map(|_| {
        let above = ui.ctx().input(|input| {
            input
                .pointer
                .hover_pos()
                .map(|position| position.y < rect.center().y)
                .unwrap_or(false)
        });
        if above { index } else { index + 1 }
    });
    if let Some(payload) = response.dnd_release_payload::<WorkspaceDrag>() {
        if let Some(to) = insertion {
            actions.push(WorkspaceAction::Drop {
                from: payload.0,
                to,
            });
        }
    }

    let painter = ui.painter();
    let background = if selected {
        theme::SELECTED_ROW
    } else if response.dragged() {
        theme::SELECTED_ROW
    } else if response.hovered() {
        theme::ROW_HOVER
    } else {
        theme::SURFACE
    };
    painter.rect_filled(rect, egui::CornerRadius::ZERO, background);
    if selected {
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
        painter.rect_filled(bar, egui::CornerRadius::ZERO, theme::ACCENT);
    }
    painter.text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &workspace.name,
        egui::FontId::proportional(theme::FONT_BODY),
        if selected {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        },
    );
    painter.text(
        egui::pos2(rect.right() - 12.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        format!("{enabled}/{}", workspace.messages.len()),
        egui::FontId::monospace(11.0),
        theme::TEXT_DISABLED,
    );
    if let Some(insert) = insertion {
        let y = if insert == index {
            rect.top()
        } else {
            rect.bottom()
        };
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            egui::Stroke::new(2.0, theme::ACCENT),
        );
    }
}

fn tail_drop_zone(ui: &mut egui::Ui, len: usize, actions: &mut Vec<WorkspaceAction>) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    if response.dnd_hover_payload::<WorkspaceDrag>().is_some() {
        ui.painter().line_segment(
            [rect.left_top(), rect.right_top()],
            egui::Stroke::new(2.0, theme::ACCENT),
        );
    }
    if let Some(payload) = response.dnd_release_payload::<WorkspaceDrag>() {
        actions.push(WorkspaceAction::Drop {
            from: payload.0,
            to: len,
        });
    }
}

fn new_workspace_row(ui: &mut egui::Ui, actions: &mut Vec<WorkspaceAction>) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.line_segment(
            [rect.left_top(), rect.right_top()],
            egui::Stroke::new(1.0, theme::BORDER),
        );
        if response.hovered() {
            painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::ROW_HOVER);
        }
        painter.text(
            egui::pos2(rect.left() + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "+ 新建工作区",
            egui::FontId::proportional(theme::FONT_BODY),
            if response.hovered() {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "新建工作区"));
    if response.clicked() || crate::ui::widgets::keyboard_activated(ui, &response) {
        actions.push(WorkspaceAction::New);
    }
}

fn apply_actions(app: &mut App, actions: Vec<WorkspaceAction>) {
    for action in actions {
        match action {
            WorkspaceAction::Switch(index) => app.switch_workspace(index),
            WorkspaceAction::Rename(index) => app.open_rename_workspace(index),
            WorkspaceAction::Duplicate(index) => app.duplicate_workspace(index),
            WorkspaceAction::Delete(index) => app.request_delete_workspace(index),
            WorkspaceAction::MoveUp(index) => {
                if index > 0 {
                    app.move_workspace(index, index - 1);
                }
            }
            WorkspaceAction::MoveDown(index) => {
                if index + 1 < app.workspaces.len() {
                    app.move_workspace(index, index + 2);
                }
            }
            WorkspaceAction::New => app.open_new_workspace(),
            WorkspaceAction::Drop { from, to } => app.move_workspace(from, to),
        }
    }
}
