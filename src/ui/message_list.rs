//! 中间消息列表。列宽固定，行高 32。

use eframe::egui;

use crate::app::App;
use crate::theme;
use crate::ui::widgets;
use crate::ui::widgets::Icon;

const ROW_HEIGHT: f32 = 32.0;
const HEADER_HEIGHT: f32 = 28.0;
const COL_STATUS: f32 = 28.0;
const COL_INDEX: f32 = 36.0;
const COL_SENT: f32 = 64.0;
const COL_OPS: f32 = 84.0;

const ACTIONS: [Icon; 3] = [Icon::Edit, Icon::Copy, Icon::Delete];
const ACTION_TOOLTIPS: [&str; 3] = ["编辑", "复制", "删除"];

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
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme::BACKGROUND))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    header(ui);
                    let row_count = app.workspace().messages.len();
                    for index in 0..row_count {
                        row(ui, app, index);
                    }
                    if row_count == 0 {
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("当前工作区没有消息")
                                    .size(theme::FONT_SMALL)
                                    .color(theme::TEXT_DISABLED),
                            );
                        });
                    }
                });
        });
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

fn row(ui: &mut egui::Ui, app: &mut App, index: usize) {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let columns = columns(rect);
    let workspace_index = app.active_workspace;
    let (enabled, text, sent_count) = {
        let message = &app.workspaces[workspace_index].messages[index];
        (message.enabled, message.text.clone(), message.sent_count)
    };
    let text_color = if enabled {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_DISABLED
    };

    let dot = egui::pos2(columns.status.center().x, rect.center().y);
    let dot_response = ui.interact(
        egui::Rect::from_center_size(dot, egui::vec2(20.0, 20.0)),
        ui.scope_id().with(("message_dot", index)),
        egui::Sense::click(),
    );
    let toggle = dot_response.clicked();
    dot_response.on_hover_text(if enabled {
        "点击禁用该条"
    } else {
        "点击启用该条"
    });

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
        action_response.on_hover_text(ACTION_TOOLTIPS[slot]);
    }

    let content_response = ui.interact(
        columns.content,
        ui.scope_id().with(("message_text", index)),
        egui::Sense::hover(),
    );
    content_response.on_hover_text(&text);

    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::ROW_HOVER);
    }
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, theme::BORDER),
    );
    painter.circle_filled(
        dot,
        3.5,
        if enabled {
            theme::SUCCESS
        } else {
            theme::DANGER
        },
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

    if toggle {
        let message = &mut app.workspaces[workspace_index].messages[index];
        message.enabled = !message.enabled;
    }
}
