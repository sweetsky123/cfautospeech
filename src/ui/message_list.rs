//! 中间消息列表。列宽固定，行高 32，支持拖拽排序与右键菜单。

use eframe::egui;

use crate::app::App;
use crate::model::Workspace;
use crate::theme;
use crate::ui::widgets;
use crate::ui::widgets::Icon;

const ROW_HEIGHT: f32 = 32.0;
const HEADER_HEIGHT: f32 = 28.0;
const COL_STATUS: f32 = 46.0;
const COL_INDEX: f32 = 36.0;
const COL_SENT: f32 = 64.0;
const COL_OPS: f32 = 84.0;

const ACTIONS: [Icon; 3] = [Icon::Edit, Icon::Copy, Icon::Delete];
const ACTION_TOOLTIPS: [&str; 3] = ["编辑", "复制", "删除"];

#[derive(Clone, Copy)]
struct MessageDrag(usize);

enum MessageAction {
    Toggle(usize),
    Edit(usize),
    Duplicate(usize),
    ClearCounts(usize),
    ClearAllCounts,
    RequestDelete(usize),
    MoveUp(usize),
    MoveDown(usize),
    OpenNew,
    Drop { from: usize, to: usize },
}

struct Columns {
    status: egui::Rect,
    index: egui::Rect,
    content: egui::Rect,
    sent: egui::Rect,
    ops: egui::Rect,
}

fn columns(rect: egui::Rect) -> Columns {
    let status = egui::Rect::from_min_size(rect.min, egui::vec2(COL_STATUS, rect.height()));
    let index = egui::Rect::from_min_size(
        egui::pos2(status.right(), rect.top()),
        egui::vec2(COL_INDEX, rect.height()),
    );
    let ops = egui::Rect::from_min_size(
        egui::pos2(rect.right() - COL_OPS, rect.top()),
        egui::vec2(COL_OPS, rect.height()),
    );
    let sent = egui::Rect::from_min_size(
        egui::pos2(ops.left() - COL_SENT, rect.top()),
        egui::vec2(COL_SENT, rect.height()),
    );
    let content = egui::Rect::from_min_max(
        egui::pos2(index.right(), rect.top()),
        egui::pos2(sent.left(), rect.bottom()),
    );
    Columns {
        status,
        index,
        content,
        sent,
        ops,
    }
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let mut actions = Vec::new();
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme::BACKGROUND))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            let footer_height = 32.0;
            let list_height = (ui.available_height() - footer_height).max(0.0);
            let workspace = app.workspace();
            egui::ScrollArea::vertical()
                .max_height(list_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    header(ui);
                    if workspace.messages.is_empty() {
                        empty_state(ui);
                    }
                    for (index, _message) in workspace.messages.iter().enumerate() {
                        row(ui, workspace, index, &mut actions);
                    }
                    tail_drop_zone(ui, workspace.messages.len(), &mut actions);
                });
            footer(ui, &mut actions);
        });
    apply_actions(app, actions);
}

fn header(ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, HEADER_HEIGHT), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::SURFACE);
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, theme::BORDER_STRONG),
    );
    let columns = columns(rect);
    let font = egui::FontId::proportional(theme::FONT_SMALL);
    painter.text(
        columns.status.center(),
        egui::Align2::CENTER_CENTER,
        "状态",
        font.clone(),
        theme::TEXT_SECONDARY,
    );
    painter.text(
        columns.index.center(),
        egui::Align2::CENTER_CENTER,
        "序号",
        font.clone(),
        theme::TEXT_SECONDARY,
    );
    painter.text(
        egui::pos2(columns.content.left() + 8.0, columns.content.center().y),
        egui::Align2::LEFT_CENTER,
        "消息内容",
        font.clone(),
        theme::TEXT_SECONDARY,
    );
    painter.text(
        egui::pos2(columns.sent.right() - 8.0, columns.sent.center().y),
        egui::Align2::RIGHT_CENTER,
        "已发次数",
        font.clone(),
        theme::TEXT_SECONDARY,
    );
    painter.text(
        columns.ops.center(),
        egui::Align2::CENTER_CENTER,
        "操作",
        font,
        theme::TEXT_SECONDARY,
    );
}

fn row(ui: &mut egui::Ui, workspace: &Workspace, index: usize, actions: &mut Vec<MessageAction>) {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::click_and_drag());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let columns = columns(rect);
    let message = &workspace.messages[index];
    let enabled = message.enabled;
    let sent_count = message.sent_count;
    let text = message.text.clone();
    let row_count = workspace.messages.len();
    let text_color = if enabled {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_DISABLED
    };

    let tag_rect = egui::Rect::from_center_size(columns.status.center(), egui::vec2(40.0, 20.0));
    let dot_response = ui.interact(
        tag_rect,
        ui.scope_id().with(("message_dot", index)),
        egui::Sense::click(),
    );
    let dot_tip = if enabled {
        "点击禁用该条"
    } else {
        "点击启用该条"
    };
    if dot_response.clicked() || widgets::keyboard_activated(ui, &dot_response) {
        actions.push(MessageAction::Toggle(index));
    }
    dot_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, dot_tip));
    let tag_hovered = dot_response.hovered();
    dot_response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(dot_tip);

    let mut action_rects = [egui::Rect::NOTHING; 3];
    let mut action_hover = [false; 3];
    for (slot, rect_slot) in action_rects.iter_mut().enumerate() {
        let center = egui::pos2(
            columns.ops.center().x + (slot as f32 - 1.0) * 18.0,
            rect.center().y,
        );
        let button_rect = egui::Rect::from_center_size(center, egui::vec2(22.0, 22.0));
        *rect_slot = button_rect;
        let action_response = ui.interact(
            button_rect,
            ui.scope_id().with(("message_action", index, slot)),
            egui::Sense::click(),
        );
        action_hover[slot] = action_response.hovered();
        if action_response.clicked() || widgets::keyboard_activated(ui, &action_response) {
            actions.push(match slot {
                0 => MessageAction::Edit(index),
                1 => MessageAction::Duplicate(index),
                _ => MessageAction::RequestDelete(index),
            });
        }
        action_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, ACTION_TOOLTIPS[slot])
        });
        action_response.on_hover_text(ACTION_TOOLTIPS[slot]);
    }

    let content_response = ui.interact(
        columns.content,
        ui.scope_id().with(("message_text", index)),
        egui::Sense::hover(),
    );
    content_response.on_hover_text(&text);

    if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        actions.push(MessageAction::Edit(index));
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::ListItem, true, format!("消息 {}", index + 1))
    });

    let clear_rect = egui::Rect::from_min_size(
        egui::pos2(columns.sent.left() + 2.0, rect.top()),
        egui::vec2(30.0, rect.height()),
    );
    let clear_response = ui.interact(
        clear_rect,
        ui.scope_id().with(("message_clear", index)),
        egui::Sense::click(),
    );
    if sent_count > 0
        && (clear_response.clicked() || widgets::keyboard_activated(ui, &clear_response))
    {
        actions.push(MessageAction::ClearCounts(index));
    }
    clear_response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            sent_count > 0,
            format!("清零第 {} 条已发次数", index + 1),
        )
    });
    let clear_response = if sent_count > 0 {
        clear_response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("清零该条已发次数")
    } else {
        clear_response.on_hover_text("已发次数为 0")
    };

    let press_in_controls = ui
        .ctx()
        .input(|input| input.pointer.press_origin())
        .map(|position| {
            columns.ops.contains(position)
                || columns.status.contains(position)
                || clear_rect.contains(position)
        })
        .unwrap_or(false);
    if !press_in_controls {
        response.dnd_set_drag_payload(MessageDrag(index));
    }
    let insertion = response.dnd_hover_payload::<MessageDrag>().map(|_| {
        let above = ui.ctx().input(|input| {
            input
                .pointer
                .hover_pos()
                .map(|position| position.y < rect.center().y)
                .unwrap_or(false)
        });
        if above { index } else { index + 1 }
    });
    if let Some(payload) = response.dnd_release_payload::<MessageDrag>() {
        if let Some(to) = insertion {
            actions.push(MessageAction::Drop {
                from: payload.0,
                to,
            });
        }
    }

    response.context_menu(|ui| {
        ui.set_min_width(96.0);
        if ui.button("编辑文本").clicked() {
            actions.push(MessageAction::Edit(index));
            ui.close();
        }
        let toggle_label = if enabled {
            "禁用该条"
        } else {
            "启用该条"
        };
        if ui.button(toggle_label).clicked() {
            actions.push(MessageAction::Toggle(index));
            ui.close();
        }
        if ui.button("复制条目").clicked() {
            actions.push(MessageAction::Duplicate(index));
            ui.close();
        }
        if ui
            .add_enabled(sent_count > 0, egui::Button::new("清零已发次数"))
            .clicked()
        {
            actions.push(MessageAction::ClearCounts(index));
            ui.close();
        }
        if ui
            .add_enabled(index > 0, egui::Button::new("上移"))
            .clicked()
        {
            actions.push(MessageAction::MoveUp(index));
            ui.close();
        }
        if ui
            .add_enabled(index + 1 < row_count, egui::Button::new("下移"))
            .clicked()
        {
            actions.push(MessageAction::MoveDown(index));
            ui.close();
        }
        if ui.button("删除").clicked() {
            actions.push(MessageAction::RequestDelete(index));
            ui.close();
        }
    });

    let painter = ui.painter();
    if response.dragged() {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::SELECTED_ROW);
    } else if response.hovered() {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::ROW_HOVER);
    }
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, theme::BORDER),
    );
    let (tag_bg, tag_fg) = if enabled {
        (theme::SUCCESS_BG, theme::SUCCESS)
    } else {
        (theme::DANGER_BG, theme::DANGER)
    };
    painter.rect_filled(tag_rect, egui::CornerRadius::same(2), tag_bg);
    widgets::stroke_rect(
        painter,
        tag_rect,
        egui::Stroke::new(if tag_hovered { 1.5 } else { 1.0 }, tag_fg),
    );
    painter.text(
        tag_rect.center(),
        egui::Align2::CENTER_CENTER,
        if enabled { "启用" } else { "禁用" },
        egui::FontId::proportional(11.0),
        tag_fg,
    );
    painter.text(
        columns.index.center(),
        egui::Align2::CENTER_CENTER,
        format!("{}", index + 1),
        egui::FontId::monospace(12.0),
        text_color,
    );

    let mut job = egui::text::LayoutJob::single_section(
        text,
        egui::TextFormat {
            font_id: egui::FontId::proportional(theme::FONT_BODY),
            color: text_color,
            ..Default::default()
        },
    );
    job.wrap.max_width = (columns.content.width() - 16.0).max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = painter.layout_job(job);
    painter.galley(
        egui::pos2(
            columns.content.left() + 8.0,
            columns.content.center().y - galley.size().y / 2.0,
        ),
        galley,
        text_color,
    );

    painter.text(
        egui::pos2(clear_rect.left() + 2.0, clear_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "清零",
        egui::FontId::proportional(10.0),
        if sent_count == 0 {
            theme::TEXT_DISABLED
        } else if clear_response.hovered() {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        },
    );
    painter.text(
        egui::pos2(columns.sent.right() - 8.0, columns.sent.center().y),
        egui::Align2::RIGHT_CENTER,
        format!("{sent_count}"),
        egui::FontId::monospace(12.0),
        if enabled {
            theme::TEXT_SECONDARY
        } else {
            theme::TEXT_DISABLED
        },
    );

    for slot in 0..3 {
        let color = if action_hover[slot] {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        };
        widgets::paint_icon(painter, action_rects[slot], ACTIONS[slot], color);
    }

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

fn tail_drop_zone(ui: &mut egui::Ui, len: usize, actions: &mut Vec<MessageAction>) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_HEIGHT),
        egui::Sense::hover(),
    );
    if !ui.is_rect_visible(rect) {
        return;
    }
    if response.dnd_hover_payload::<MessageDrag>().is_some() {
        ui.painter().line_segment(
            [rect.left_top(), rect.right_top()],
            egui::Stroke::new(2.0, theme::ACCENT),
        );
    }
    if let Some(payload) = response.dnd_release_payload::<MessageDrag>() {
        actions.push(MessageAction::Drop {
            from: payload.0,
            to: len,
        });
    }
}

fn empty_state(ui: &mut egui::Ui) {
    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new("当前工作区没有消息")
                .size(theme::FONT_SMALL)
                .color(theme::TEXT_DISABLED),
        );
    });
    ui.add_space(8.0);
}

fn footer(ui: &mut egui::Ui, actions: &mut Vec<MessageAction>) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::hover());
    let new_rect = egui::Rect::from_min_max(
        rect.left_top(),
        egui::pos2(rect.left() + 160.0, rect.bottom()),
    );
    let clear_rect = egui::Rect::from_min_max(
        egui::pos2(rect.right() - 116.0, rect.top()),
        rect.right_bottom(),
    );
    let new_response = ui.interact(
        new_rect,
        ui.scope_id().with("footer_new"),
        egui::Sense::click(),
    );
    let clear_response = ui.interact(
        clear_rect,
        ui.scope_id().with("footer_clear"),
        egui::Sense::click(),
    );
    let hovered = new_response.hovered() || clear_response.hovered();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.line_segment(
            [rect.left_top(), rect.right_top()],
            egui::Stroke::new(1.0, theme::BORDER_STRONG),
        );
        if hovered {
            painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::ROW_HOVER);
        }
        let font = egui::FontId::proportional(theme::FONT_BODY);
        painter.text(
            egui::pos2(rect.left() + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "+ 新建消息",
            font.clone(),
            if new_response.hovered() {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
        painter.text(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "清零全部次数",
            font,
            if clear_response.hovered() {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
        );
    }
    new_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "新建消息"));
    clear_response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "清零全部次数"));
    let clear_response = clear_response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("清零当前工作区全部消息的已发次数");
    if new_response.clicked() || widgets::keyboard_activated(ui, &new_response) {
        actions.push(MessageAction::OpenNew);
    }
    if clear_response.clicked() || widgets::keyboard_activated(ui, &clear_response) {
        actions.push(MessageAction::ClearAllCounts);
    }
}

fn apply_actions(app: &mut App, actions: Vec<MessageAction>) {
    for action in actions {
        match action {
            MessageAction::Toggle(index) => app.toggle_message(index),
            MessageAction::Edit(index) => app.open_edit_message(index),
            MessageAction::Duplicate(index) => app.duplicate_message(index),
            MessageAction::ClearCounts(index) => app.clear_sent_count(index),
            MessageAction::ClearAllCounts => app.clear_all_sent_counts(),
            MessageAction::RequestDelete(index) => app.request_delete_message(index),
            MessageAction::MoveUp(index) => {
                if index > 0 {
                    app.move_message(index, index - 1);
                }
            }
            MessageAction::MoveDown(index) => {
                if index + 1 < app.workspace().messages.len() {
                    app.move_message(index, index + 2);
                }
            }
            MessageAction::OpenNew => app.open_new_message(),
            MessageAction::Drop { from, to } => app.move_message(from, to),
        }
    }
}
