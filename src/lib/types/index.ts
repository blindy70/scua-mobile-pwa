export interface DetalleDef {
  id: string
  botonera_id: string
  name: string
  options: string
}

export interface TagButton {
  id: string
  botonera_id: string
  code: string
  label: string
  accion?: string
  color: string
  mode: 'auto' | 'manual' | 'etiqueta'
  pre_seconds: number
  post_seconds: number
  atajo: string
  links: string
  detalles?: string
  detalle_mode?: string
  detalle_order?: string
  detalle_zone_names?: string
  detalle_atajos?: string
  width?: number
  height?: number
  x?: number
  y?: number
  sort_order?: number
}

export interface Botonera {
  id: string
  name: string
  created_at: string
}

export interface TagEvent {
  id: string
  project_id: string
  code: string
  label: string
  color: string
  mode: string
  start_time: number
  end_time: number
  created_at: string
  detalle_values?: string
  flagged?: boolean
  comment?: string
  start_action?: string
  start_detalles?: string
  end_action?: string
  end_detalles?: string
  fav_order?: number | null
}

export interface Project {
  id: string
  name: string
  video_path: string
  created_at: string
  season?: string
  comments?: string
  botonera_id?: string
  source_type?: 'file' | 'live'
  home_team?: string
  away_team?: string
  match_date?: string
  result?: string
  competition?: string
  matchday?: string
  folder_id?: string
}

export interface Folder {
  id: string
  name: string
  created_at: string
  parent_id?: string | null
}

export interface ClipExport {
  input_path: string
  output_path: string
  start_time: number
  end_time: number
  label: string
}

export interface DrawingPoint {
  x: number
  y: number
}

export interface DrawingStroke {
  tool: 'pen' | 'line' | 'arrow' | 'circle' | 'rectangle' | 'text' | 'spotlight' | 'curved-arrow' | 'highlighter' | 'polygon' | 'angle' | 'circle-center'
  points: DrawingPoint[]
  color: string
  width: number
  opacity?: number
  text?: string
  eventId?: string
  freezeDuration?: number
  frameTime?: number
}

export interface DrawingAnnotation {
  id: string
  project_id: string
  start_time: number
  end_time: number
  strokes: DrawingStroke[]
}


