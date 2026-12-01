import { describe, expect, it } from 'vitest';
import type { Entity } from './types';
import { contactTime, positionAt } from './physics';
it('Blender dimensions set ground contact at the actual mesh bottom',()=>{
  const object:Entity={id:'3d',label:'',shape:'sphere',color:'#FFFFFF',size:.5,dimensions:{x:1,y:2,z:1},position:{x:0,y:4,z:1},motion:{kind:'ballistic',velocity:{x:0,y:0,z:1},acceleration:{x:0,y:-2,z:0},stopAtGround:true}};
  expect(contactTime(object,0)).toBeCloseTo(Math.sqrt(3));
  expect(positionAt(object,3,0).y).toBeCloseTo(1);
  expect(positionAt(object,3,0).z).toBeCloseTo(1+Math.sqrt(3));
});

const falling: Entity = {
  id: 'ball', label: 'Quả cầu', shape: 'sphere', color: '#52D6D3', size: 0.5,
  position: { x: -1, y: 20, z: 0 },
  motion: { kind: 'ballistic', velocity: { x: 2, y: 0, z: 0 }, acceleration: { x: 0, y: -10, z: 0 }, stopAtGround: true },
};

describe('deterministic scene physics', () => {
  it('freezes every ballistic axis at the first downward ground contact', () => {
    const contact = Math.sqrt(3.9);
    expect(contactTime(falling, 0)).toBeCloseTo(contact, 10);
    const p = positionAt(falling, 4, 0);
    expect(p.x).toBeCloseTo(-1 + 2 * contact, 10);
    expect(p.y).toBeCloseTo(falling.size, 10);
    expect(p.z).toBe(0);
  });

  it('keeps a static entity at its origin', () => {
    const entity: Entity = { ...falling, motion: { kind: 'static' } };
    expect(positionAt(entity, 12, null)).toEqual({ x: -1, y: 20, z: 0 });
  });

  it('evaluates harmonic motion from the declared origin', () => {
    const entity: Entity = { ...falling, motion: { kind: 'harmonic', amplitude: { x: 2, y: 0, z: 0 }, omega: 2, phase: 0 } };
    expect(positionAt(entity, 0, null)).toEqual({ x: 1, y: 20, z: 0 });
  });

  it('interpolates keyframes and clamps after the final frame', () => {
    const entity: Entity = { ...falling, motion: { kind: 'keyframes', frames: [
      { t: 0, x: 0, y: 0, z: 0 }, { t: 2, x: 4, y: 6, z: 2 },
    ] } };
    expect(positionAt(entity, 1, null)).toEqual({ x: 2, y: 3, z: 1 });
    expect(positionAt(entity, 4, null)).toEqual({ x: 4, y: 6, z: 2 });
  });

  it('finds the small downward contact root without cancellation', () => {
    const entity: Entity = {
      ...falling,
      position: { x: 0, y: 1.5 },
      motion: {
        kind: 'ballistic', velocity: { x: 0, y: -1e16 },
        acceleration: { x: 0, y: 1 },
      },
    };
    expect(contactTime(entity, 0)).toBeCloseTo(1e-16, 30);
  });

  it('preserves finite contact times when normalized acceleration underflows', () => {
    const entity: Entity = {
      ...falling,
      shape: 'text',
      position: { x: 0, y: 1e300 },
      motion: {
        kind: 'ballistic', velocity: { x: 0, y: 0 },
        acceleration: { x: 0, y: -1e-300 },
      },
    };
    expect(contactTime(entity, 0) / (Math.SQRT2 * 1e300)).toBeCloseTo(1, 14);
  });

  it('keeps harmonic positions finite when the raw phase product overflows', () => {
    const entity: Entity = {
      ...falling,
      motion: { kind: 'harmonic', amplitude: { x: 1, y: 0 }, omega: 1e308, phase: 1e308 },
    };
    const position = positionAt(entity, 2, null);
    expect(Number.isFinite(position.x)).toBe(true);
    expect(Number.isFinite(position.y)).toBe(true);
  });
});

