import { describe, expect, test } from 'vitest';
import { orthographicFrame, worldUnitsForPixels } from './camera';

describe('orthographicFrame', () => {
  test('preserves scene proportions in a wide viewport', () => {
    expect(orthographicFrame({ xMin: -5, xMax: 5, yMin: -5, yMax: 5 }, 2)).toEqual({
      centerX: 0,
      centerY: 0,
      width: 22,
      height: 11,
    });
  });

  test('preserves scene proportions in a portrait viewport', () => {
    expect(orthographicFrame({ xMin: 0, xMax: 10, yMin: 0, yMax: 4 }, 0.5)).toEqual({
      centerX: 5,
      centerY: 2,
      width: 11,
      height: 22,
    });
  });
});

test('worldUnitsForPixels keeps labels readable at different scene scales', () => {
  expect(worldUnitsForPixels(22, 440, 48)).toBeCloseTo(2.4);
  expect(worldUnitsForPixels(10, 1000, 48)).toBeCloseTo(0.48);
});
