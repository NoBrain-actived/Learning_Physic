export type XYZ = { x: number; y: number; z: number };
export type SimulationUnit = 'kg'|'m'|'s'|'m/s'|'m/s2'|'N'|'N/m'|'kg/s'|'1'|'rad'|'1/s'|'kg/m3';
export type SimulationQuantity = { id: string; label: string; value: number; unit: SimulationUnit; source: {kind:'given';quote:string}|{kind:'assumption';reason:string} };
export type SimulationBody = {entityId:string;type:'dynamic'|'fixed';mass?:string;density?:string;depth?:string;friction?:string;restitution?:string;damping?:string;initialVelocity?:Partial<Record<'x'|'y'|'z',string>>;interactive?:boolean;collider?:'auto'|'box'|'sphere'|'cylinder'|'none'};
export type SimulationJoint = {id:string;kind:'rope'|'spring'|'spherical'|'revolute';a:string;b:string;anchorA:XYZ;anchorB:XYZ;length?:string;stiffness?:string;damping?:string;axis?:XYZ};
export type SimulationSpec = { version:1;engine:'rapier3d';quantities:SimulationQuantity[];gravity?:{magnitude:string};bodies:SimulationBody[];fluids?:Array<{id:string;entityId:string;density:string;bodies:string[];linearDrag?:string;angularDamping?:string}>;forces?:Array<{id:string;body:string;direction:XYZ;magnitude:string}>;joints?:SimulationJoint[];assumptions?:string[] };
