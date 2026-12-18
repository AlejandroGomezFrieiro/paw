--- The gestures of the pointer and of the frontends, by name: `act`. The
--- module that owns a gesture puts it here (`gestures.act.fold = fn`), and
--- each frontend calls it by its name. `paw.frontend.act` is the same
--- table. The module is in a low layer, so a module of any layer can put
--- or call a gesture.
local type types = require("paw.types")

local type Point = {number, number}

local record M
  type Point = Point
  --- What the render dialog of the window gives `act.render`.
  record RenderRequest
    path: string
    range: string
    format: string
    quality: string
    bits: number
    tail: number
    normalize: number
    dither: boolean
    mono: boolean
    stems: boolean
    tags: types.RenderTags
  end

  --- A line of the window's "Add a device" box.
  record DeviceFound
    kind: string
    line: string
  end

  --- What `act.drop` did.
  record Dropped
    open: string
    clips: {integer}
    refused: integer
  end

  --- The pointer's gestures (`paw.frontend.act`): each is a function of the
  --- frontend's arguments. Other modules add their own.
  record Act
    clear_clip_selection: function()
    select: function(part: integer, beat?: number)
    select_clip: function(id: integer, beat?: number, mode?: string)
    select_clips_box: function(row0: integer, beat0: number, row1: integer, beat1: number, mode?: string): integer
    select_all_clips: function()
    move_clip: function(id: integer, start: number, part?: integer, copy?: boolean): integer
    drag_clips: function(id: integer, dbeat: number, drows?: number, copy?: boolean, free?: boolean): {integer}
    trim_clips: function(id: integer, edge: string, dbeat: number, free?: boolean, slip?: boolean): {integer}
    stretch_clips: function(id: integer, dbeat: number): {integer}
    stretch_clip: function(id: integer, what: string)
    warp_add: function(id: integer, beat: number)
    warp_move: function(id: integer, index: integer, beat: number, free?: boolean)
    warp_remove: function(id: integer, index: integer)
    set_fade: function(id: integer, which: string, beats: number)
    set_clip_gain: function(id: integer, db: number)
    resize_clip: function(id: integer, length: number)
    tempo_mark: function(action: string, kind: string, beat: number, to?: number)
    tempo_lane: function(on?: boolean): boolean
    tempo_point_add: function(beat: number, fraction: number)
    tempo_point_move: function(beat: number, to: number, fraction: number)
    tempo_point_remove: function(beat: number)
    tempo_point_ramp: function(beat: number): boolean
    tempo_draw: function(points: {Point})
    add_clip: function(part: integer, beat: number): integer
    open_clip: function(id: integer)
    record: function()
    close_roll: function()
    clip_command: function(id: integer, beat: number, line: string)
    menu_target: function(id: integer, beat?: number)
    part_command: function(id: integer, line: string)
    toggle_offline: function(id: integer)
    restart_device: function(id: integer)
    menu: function(kind: string, index: integer, target?: integer, beat?: number)
    band: function(band: integer, index: integer)
    set_loop: function(from: number, to: number)
    float_pointer: function(kind: string, line: integer, col?: integer)
    split_clips: function(): boolean
    glue_clips: function()
    menu_split: function(id: integer)
    menu_glue: function(id: integer)
    set_loop_edge: function(edge: string, beat: number)
    set_punch_edge: function(edge: string, beat: number, free?: boolean)
    set_punch: function(from: number, to: number)
    take_lanes: function(part: integer): boolean
    comp: function(part: integer, take: integer, from: number, to: number, free?: boolean): integer
    take_click: function(part: integer, take: integer, beat: number): integer
    ruler_click: function(beat: number)
    select_range: function(row0: integer, beat0: number, row1: integer, beat1: number)
    focus: function(on: boolean)
    keys: function(keys: string)
    set_volume: function(part: integer, db: number)
    hold: function(part: integer, target: string, device: integer, param: string, on: boolean)
    leave: function(how: string, what: string)
    chosen: function(kind: string, path: string)
    drop: function(paths: {string}, row?: integer, beat?: number): Dropped
    hide_lane_rows: function(lane: integer)
    lane_rows: function(part: integer): boolean
    render: function(o: RenderRequest)
    set_output: function(part: integer, target?: integer)
    add_send: function(part: integer, target: integer, level?: number)
    set_send: function(part: integer, index: integer, level?: number, pre?: boolean)
    remove_send: function(part: integer, index: integer)
    route_pair: function(device: integer, pair: integer, index: integer)
    spread_outputs: function(device: integer)
    choose_sidechain: function(device: integer, index: integer)
    set_pan: function(part: integer, pan: number)
    toggle: function(part: integer, flag: string)
    choose_input: function(part: integer, group: string, index: integer)
    choose_engine: function(group: string, index: integer)
    pick_device: function(part: integer, index: integer)
    rename_part: function(part: integer, name: string)
    color_part: function(part: integer, colour: string)
    move_part: function(part: integer, index: integer)
    set_part_height: function(part: integer, share: number)
    set_flag: function(part: integer, flag: string, on: boolean)
    sweep_flag: function(row0: integer, row1: integer, flag: string, on: boolean)
    fold: function(part: integer)
    add_note: function(clip: integer, pitch: integer, start: number, length?: number, free?: boolean): integer
    context_click: function(clip: integer, beat: number, pitch: number)
    roll_activate: function(_: integer, id: number)
    roll_toggle_clip: function(_: integer, id: number)
    roll_show_part: function(_: integer, id: number)
    select_note: function(clip: integer, index: integer, mode?: string)
    select_notes_box: function(
      clip: integer, beat0: number, pitch0: number, beat1: number, pitch1: number, mode?: string
    ): integer
    select_all_notes: function(clip: integer)
    clear_note_selection: function()
    drag_notes: function(
      clip: integer,
      index: integer,
      dbeat: number,
      dpitch?: number,
      copy?: boolean,
      free?: boolean,
      pitch_of?: function(integer): integer
    )
    stretch_notes: function(clip: integer, index: integer, dstart?: number, dlength?: number, free?: boolean): boolean
    remove_note: function(clip: integer, index: integer)
    remove_chosen_notes: function(clip: integer): boolean
    move_note: function(clip: integer, index: integer, start: number, pitch: integer): integer
    resize_note: function(clip: integer, index: integer, length: number)
    set_velocity: function(clip: integer, index: integer, velocity: number): integer
    audition: function(clip: integer, pitch: integer)
    erase_notes: function(clip: integer, points: {Point}): integer
    select_pitches: function(clip: integer, low: number, high: number, mode?: string): integer
    draw_velocities: function(clip: integer, points: {Point}, reach?: number): integer
    set_note_length: function(length?: number)
    toggle_note_snap: function()
    quantize_notes: function(clip: integer, strength?: number): integer
    roll_seek: function(clip: integer, beat: number)
    lane: function(part: integer, target: types.LaneTarget, device?: integer, param?: string): integer
    add_point: function(lane: integer, beat: number, fraction: number)
    move_point: function(lane: integer, index: integer, beat: number, fraction: number)
    draw_lane: function(lane: integer, points: {Point})
    toggle_lane: function(lane: integer)
    clear_lane: function(lane: integer)
    draw_controls: function(clip: integer, kind: types.ControlType, number: integer, points: {Point})
    clear_controls: function(clip: integer, kind: types.ControlType, number: integer)
    select_control: function(clip: integer, place: integer, mode: integer | string)
    select_controls: function(
      clip: integer,
      kind: string,
      number: integer,
      beat0: number,
      low: number,
      beat1: number,
      high: number,
      mode: integer | string
    ): integer
    select_all_controls: function(clip: integer, kind: string, number: integer): integer
    clear_control_selection: function(clip: integer)
    move_controls: function(clip: integer, dbeat: number, dfraction: number, free?: boolean | integer): integer
    remove_chosen_controls: function(clip: integer): integer
    line_controls: function(
      clip: integer,
      kind: string,
      number: integer,
      beat0: number,
      f0: number,
      beat1: number,
      f1: number,
      free?: boolean | integer
    ): integer
    open_event_list: function(clip: integer)
    remove_point: function(lane: integer, index: integer)
    set_param: function(device: integer, key: string, fraction: number)
    reset_param: function(device: integer, key: string)
    toggle_bypass: function(device: integer)
    add_device: function(kind: string, query?: string): integer
    move_device: function(device: integer, by: integer)
    --- A device card dropped on a part's header: the device moves there,
    --- or with Ctrl a copy of it goes there.
    drop_device: function(id: integer, part: integer, copy?: boolean)
    --- A device card dropped in the list: before the card at `index`
    --- (from 1; one past the end for last), or a copy there with Ctrl.
    place_device: function(id: integer, index: integer, copy?: boolean)
    preset_step: function(id: integer, step: integer)
    --- The names in the card's preset menu: the user's presets and those
    --- around the one loaded, then "All presets…" when there are more.
    preset_menu: function(id: integer): {string}
    preset_choose: function(id: integer, index: integer)
    --- The window's "Add a device" box: the devices matching what is
    --- typed, each as the line to show and its kind.
    search_devices: function(query: string): {DeviceFound}
    toggle_favourite: function(kind: string): boolean
    --- A preset command, on the device clicked: it is selected in the panel first.
    device_command: function(id: integer, line: string)
  end

  --- The gestures, by name.
  act: Act
end

M.act = {}

return M
