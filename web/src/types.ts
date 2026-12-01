export type Vector3Data = { x: number; y: number; z?: number };
export type Keyframe = Vector3Data & { t: number };

export type Motion =
  | { kind: 'static' }
  | { kind: 'ballistic'; velocity: Vector3Data; acceleration: Vector3Data; stopAtGround?: boolean }
  | { kind: 'harmonic'; amplitude: Vector3Data; omega: number; phase: number }
  | { kind: 'keyframes'; frames: Keyframe[] };

export type Entity = {
  id: string;
  label: string;
  shape: 'sphere' | 'box' | 'cylinder' | 'line' | 'polyline' | 'text' | 'model';
  color: string;
  size: number;
  height?: number;
  position: Vector3Data;
  motion: Motion;
  trail?: boolean;
  points?: Vector3Data[];
  dimensions?: Vector3Data;
  rotation?: Vector3Data;
  angularVelocity?: Vector3Data;
  parts?: Array<{shape: 'box'|'sphere'|'cylinder'|'cone'|'torus';position:Vector3Data;dimensions:Vector3Data;rotation?:Vector3Data;color:string}>;
};

export type SceneData = {
  dimension?: '2d' | '3d';
  duration: number;
  bounds: { xMin: number; xMax: number; yMin: number; yMax: number; zMin?: number; zMax?: number };
  groundY: number | null;
  caption: string;
  entities: Entity[];
  constraints?: Array<{kind: 'distance' | 'parallel' | 'perpendicular' | 'onLine'; a?: string; b?: string; value?: number; tolerance?: number; point?: string; line?: string}>;
};

export type Analysis = {
  givens: string[];
  questions: string[];
  principles: string[];
  calculations: string[];
  answers: string[];
  visualPlan: string[];
};

export type PhysicsResponse = {
  simulation?: import('./simulation-types').SimulationSpec | null;
  title: string;
  summary: string;
  analysis: Analysis;
  assumptions: string[];
  warnings: string[];
  prompt: string;
  scene: SceneData | null;
  source: 'ai' | 'demo' | 'saved';
  projectId?: string;
  cached?: boolean;
  saveWarning?: string;
  problem?: string;
  providerModel?: string;
  blender?: {jobId:string;url:string;version:string;entityIds:string[];geometryHash:string};
};

