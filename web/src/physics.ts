import type { Entity, Keyframe, Vector3Data } from './types';

const z = (value: Vector3Data) => value.z ?? 0;

export function contactTime(entity: Entity, groundY: number): number {
  if (entity.motion.kind !== 'ballistic') return Number.POSITIVE_INFINITY;
  const { velocity, acceleration } = entity.motion;
  const height = entity.position.y - groundY;
  if (height === 0 && velocity.y <= 0) return 0;
  if (Math.abs(acceleration.y) < 1e-12) return velocity.y < 0 ? -height / velocity.y : Number.POSITIVE_INFINITY;
  const discriminant = velocity.y ** 2 - 2 * acceleration.y * height;
  if (discriminant < 0) return Number.POSITIVE_INFINITY;
  return [
    (-velocity.y + Math.sqrt(discriminant)) / acceleration.y,
    (-velocity.y - Math.sqrt(discriminant)) / acceleration.y,
  ].filter((time) => time >= 0 && velocity.y + acceleration.y * time <= 0)
    .reduce((earliest, time) => Math.min(earliest, time), Number.POSITIVE_INFINITY);
}

export function positionAt(entity: Entity, time: number, groundY: number | null): Required<Vector3Data> {
  const origin = { x: entity.position.x, y: entity.position.y, z: z(entity.position) };
  const motion = entity.motion;
  if (motion.kind === 'static') return origin;
  if (motion.kind === 'ballistic') {
    const t = motion.stopAtGround && groundY !== null ? Math.min(time, contactTime(entity, groundY)) : time;
    return {
      x: origin.x + motion.velocity.x * t + 0.5 * motion.acceleration.x * t ** 2,
      y: origin.y + motion.velocity.y * t + 0.5 * motion.acceleration.y * t ** 2,
      z: origin.z + z(motion.velocity) * t + 0.5 * z(motion.acceleration) * t ** 2,
    };
  }
  if (motion.kind === 'harmonic') {
    const wave = Math.cos(motion.omega * time + motion.phase);
    return { x: origin.x + motion.amplitude.x * wave, y: origin.y + motion.amplitude.y * wave, z: origin.z + z(motion.amplitude) * wave };
  }
  return interpolate(motion.frames, time);
}

function interpolate(frames: Keyframe[], time: number): Required<Vector3Data> {
  if (time <= 0) return point(frames[0]);
  for (let index = 1; index < frames.length; index += 1) {
    const end = frames[index];
    if (time <= end.t) {
      const start = frames[index - 1];
      const amount = (time - start.t) / (end.t - start.t);
      return {
        x: start.x + (end.x - start.x) * amount,
        y: start.y + (end.y - start.y) * amount,
        z: z(start) + (z(end) - z(start)) * amount,
      };
    }
  }
  return point(frames.at(-1)!);
}

function point(value: Vector3Data): Required<Vector3Data> {
  return { x: value.x, y: value.y, z: z(value) };
}

