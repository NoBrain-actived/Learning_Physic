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
  shape: 'sphere' | 'box' | 'cylinder' | 'line' | 'polyline' | 'text';
  color: string;
  size: number;
  height?: number;
  position: Vector3Data;
  motion: Motion;
  trail?: boolean;
  points?: Vector3Data[];
};

export type SceneData = {
  duration: number;
  bounds: { xMin: number; xMax: number; yMin: number; yMax: number; zMin?: number; zMax?: number };
  groundY: number | null;
  caption: string;
  entities: Entity[];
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
  title: string;
  summary: string;
  analysis: Analysis;
  assumptions: string[];
  warnings: string[];
  prompt: string;
  scene: SceneData | null;
  source: 'ai' | 'demo';
  problem?: string;
  providerModel?: string;
};

