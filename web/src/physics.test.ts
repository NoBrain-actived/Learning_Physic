import { describe, expect, it } from 'vitest';
import type { Entity } from './types';
import { contactTime, positionAt } from './physics';

const falling: Entity = {
  id: 'ball', label: 'Quả cầu', shape: 'sphere', color: '#52D6D3', size: 0.5,
  position: { x: -1, y: 20, z: 0 },
  motion: { kind: 'ballistic', velocity: { x: 2, y: 0, z: 0 }, acceleration: { x: 0, y: -10, z: 0 }, stopAtGround: true },
};

describe('deterministic scene physics', () => {
  it('freezes every ballistic axis at the first downward ground contact', () => {
    expect(contactTime(falling, 0)).toBeCloseTo(2, 10);
    expect(positionAt(falling, 4, 0)).toEqual({ x: 3, y: 0, z: 0 });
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
});

