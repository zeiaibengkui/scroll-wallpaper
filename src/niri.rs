use std::{
    collections::{BTreeMap, HashMap},
    sync::mpsc::Sender,
    thread,
    time::Duration,
};

use log::{info, warn};
use niri_ipc::{Event, Request, Response, Window, Workspace, socket::Socket};

#[derive(Debug, Clone, PartialEq)]
pub struct OutputView {
    pub output: String,
    pub workspace_id: u64,
    pub workspace_index: u8,
    pub active_column: usize,
    pub active_window_id: Option<u64>,
    pub focused_window_id: Option<u64>,
    pub active_tile_x: Option<f64>,
    pub is_focused: bool,
}

#[derive(Debug, Clone)]
pub enum NiriMessage {
    Views(Vec<OutputView>),
    Disconnected(String),
}

pub fn spawn(sender: Sender<NiriMessage>) {
    thread::Builder::new()
        .name("niri-ipc".into())
        .spawn(move || {
            loop {
                match run_event_stream(&sender) {
                    Ok(()) => return,
                    Err(error) => {
                        warn!("Niri IPC disconnected: {error:#}");
                        if sender
                            .send(NiriMessage::Disconnected(error.to_string()))
                            .is_err()
                        {
                            return;
                        }
                    }
                }
                thread::sleep(Duration::from_secs(1));
            }
        })
        .expect("failed to start Niri IPC thread");
}

fn run_event_stream(sender: &Sender<NiriMessage>) -> anyhow::Result<()> {
    let mut socket = Socket::connect()?;
    match socket.send(Request::EventStream)? {
        Ok(Response::Handled) => {}
        Ok(other) => anyhow::bail!("unexpected event stream response: {other:?}"),
        Err(message) => anyhow::bail!("Niri rejected event stream: {message}"),
    }

    info!("connected to Niri event stream");
    let mut model = NiriModel::default();
    let mut previous = None;
    let mut read_event = socket.read_events();

    loop {
        let event = read_event()?;
        model.apply(event);
        let views = model.views();
        if previous.as_ref() != Some(&views) {
            previous = Some(views.clone());
            if sender.send(NiriMessage::Views(views)).is_err() {
                return Ok(());
            }
        }
    }
}

#[derive(Debug, Default)]
struct NiriModel {
    workspaces: HashMap<u64, Workspace>,
    windows: HashMap<u64, Window>,
    overview_open: bool,
}

impl NiriModel {
    fn apply(&mut self, event: Event) {
        match event {
            Event::WorkspacesChanged { workspaces } => {
                self.workspaces = workspaces
                    .into_iter()
                    .map(|workspace| (workspace.id, workspace))
                    .collect();
            }
            Event::WorkspaceActivated { id, focused } => {
                let output = self
                    .workspaces
                    .get(&id)
                    .and_then(|workspace| workspace.output.clone());

                if focused {
                    for workspace in self.workspaces.values_mut() {
                        workspace.is_focused = false;
                    }
                }

                for workspace in self.workspaces.values_mut() {
                    if workspace.output == output {
                        workspace.is_active = workspace.id == id;
                    }
                    if focused && workspace.id == id {
                        workspace.is_focused = true;
                    }
                }
            }
            Event::WorkspaceUrgencyChanged { id, urgent } => {
                if let Some(workspace) = self.workspaces.get_mut(&id) {
                    workspace.is_urgent = urgent;
                }
            }
            Event::WorkspaceActiveWindowChanged {
                workspace_id,
                active_window_id,
            } => {
                if let Some(workspace) = self.workspaces.get_mut(&workspace_id) {
                    workspace.active_window_id = active_window_id;
                }
            }
            Event::WindowsChanged { windows } => {
                self.windows = windows
                    .into_iter()
                    .map(|window| (window.id, window))
                    .collect();
            }
            Event::WindowOpenedOrChanged { window } => {
                self.windows.insert(window.id, window);
            }
            Event::WindowClosed { id } => {
                self.windows.remove(&id);
                for workspace in self.workspaces.values_mut() {
                    if workspace.active_window_id == Some(id) {
                        workspace.active_window_id = None;
                    }
                }
            }
            Event::WindowFocusChanged { id } => {
                for window in self.windows.values_mut() {
                    window.is_focused = Some(window.id) == id;
                }
            }
            Event::WindowLayoutsChanged { changes } => {
                for (id, layout) in changes {
                    if let Some(window) = self.windows.get_mut(&id) {
                        window.layout = layout;
                    }
                }
            }
            Event::OverviewOpenedOrClosed { is_open } => {
                self.overview_open = is_open;
            }
            _ => {}
        }
    }

    fn views(&self) -> Vec<OutputView> {
        let mut by_output: BTreeMap<String, Vec<&Workspace>> = BTreeMap::new();
        for workspace in self.workspaces.values() {
            if let Some(output) = &workspace.output {
                by_output.entry(output.clone()).or_default().push(workspace);
            }
        }

        by_output
            .into_iter()
            .filter_map(|(output, workspaces)| {
                let workspace = workspaces.iter().copied().find(|ws| ws.is_active)?;
                let active_window = workspace
                    .active_window_id
                    .and_then(|id| self.windows.get(&id))
                    .filter(|window| window.workspace_id == Some(workspace.id));
                let focused_window_id = active_window
                    .filter(|window| window.is_focused)
                    .map(|window| window.id);

                let active_column = active_window
                    .and_then(|window| window.layout.pos_in_scrolling_layout)
                    .map(|position| position.0)
                    .unwrap_or(1);
                let active_tile_x = active_window
                    .and_then(|window| window.layout.tile_pos_in_workspace_view)
                    .map(|position| position.0);

                Some(OutputView {
                    output,
                    workspace_id: workspace.id,
                    workspace_index: workspace.idx.max(1),
                    active_column: active_column.max(1),
                    active_window_id: workspace.active_window_id,
                    focused_window_id,
                    active_tile_x,
                    is_focused: workspace.is_focused,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use niri_ipc::WindowLayout;

    fn workspace(id: u64, idx: u8, active: bool) -> Workspace {
        Workspace {
            id,
            idx,
            name: None,
            output: Some("DP-2".into()),
            is_urgent: false,
            is_active: active,
            is_focused: active,
            active_window_id: None,
        }
    }

    fn window(id: u64, workspace_id: u64, column: usize) -> Window {
        Window {
            id,
            title: None,
            app_id: None,
            pid: None,
            workspace_id: Some(workspace_id),
            is_focused: false,
            is_floating: false,
            is_urgent: false,
            layout: WindowLayout {
                pos_in_scrolling_layout: Some((column, 1)),
                tile_size: (100.0, 100.0),
                window_size: (100, 100),
                tile_pos_in_workspace_view: Some((120.0, 0.0)),
                window_offset_in_tile: (0.0, 0.0),
            },
            focus_timestamp: None,
        }
    }

    #[test]
    fn derives_active_workspace_and_column() {
        let mut model = NiriModel::default();
        let mut ws = workspace(10, 2, true);
        ws.active_window_id = Some(20);
        model.workspaces.insert(10, ws);
        model.windows.insert(20, window(20, 10, 3));

        let views = model.views();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].workspace_index, 2);
        assert_eq!(views[0].active_column, 3);
        assert_eq!(views[0].active_window_id, Some(20));
        assert_eq!(views[0].active_tile_x, Some(120.0));
    }

    #[test]
    fn workspace_activation_updates_previous_workspace() {
        let mut model = NiriModel::default();
        model.workspaces.insert(1, workspace(1, 1, true));
        model.workspaces.insert(2, workspace(2, 2, false));

        model.apply(Event::WorkspaceActivated {
            id: 2,
            focused: true,
        });

        assert!(!model.workspaces[&1].is_active);
        assert!(model.workspaces[&2].is_active);
        assert!(model.workspaces[&2].is_focused);
    }
}
