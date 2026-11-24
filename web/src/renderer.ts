import * as THREE from 'three';
import { orthographicFrame, worldUnitsForPixels } from './camera';
import { positionAt } from './physics';
import { readableLabelColor } from './labels';
import type { Entity, PhysicsResponse, SceneData, Vector3Data } from './types';

export class PhysicsRenderer {
  readonly canvas: HTMLCanvasElement;
  private readonly renderer: THREE.WebGLRenderer;
  private readonly world = new THREE.Scene();
  private readonly camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.01, 200);
  private readonly sceneRoot = new THREE.Group();
  private readonly meshes = new Map<string, THREE.Object3D>();
  private scene: SceneData | null = null;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: false, powerPreference: 'high-performance' });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.world.background = new THREE.Color('#07131F');
    this.world.add(this.sceneRoot);
    this.resize();
  }

  load(response: PhysicsResponse): void {
    this.clear();
    this.scene = response.scene;
    if (!this.scene) return;
    this.frameCamera(this.scene);
    this.addGround(this.scene);
    for (const entity of this.scene.entities) {
      const object = this.createEntity(entity);
      object.userData.entity = entity;
      object.position.copy(toVector(positionAt(entity, 0, this.scene.groundY)));
      this.meshes.set(entity.id, object);
      this.sceneRoot.add(object);
      if (entity.trail && entity.motion.kind !== 'static') this.addTrail(entity, this.scene);
    }
    this.scaleLabels();
    void this.renderer.compileAsync(this.world, this.camera);
  }

  renderAt(time: number): void {
    if (this.scene) {
      for (const entity of this.scene.entities) {
        this.meshes.get(entity.id)?.position.copy(toVector(positionAt(entity, time, this.scene.groundY)));
      }
    }
    this.renderer.render(this.world, this.camera);
  }

  resize(): void {
    const width = Math.max(1, this.canvas.clientWidth);
    const height = Math.max(1, this.canvas.clientHeight);
    this.renderer.setSize(width, height, false);
    if (this.scene) this.frameCamera(this.scene);
  }

  dispose(): void {
    this.clear();
    this.renderer.dispose();
  }

  private clear(): void {
    this.meshes.clear();
    for (const child of [...this.sceneRoot.children]) {
      child.traverse((object) => {
        const mesh = object as THREE.Mesh;
        mesh.geometry?.dispose();
        const materials = Array.isArray(mesh.material) ? mesh.material : mesh.material ? [mesh.material] : [];
        materials.forEach((material) => {
          if (object instanceof THREE.Sprite) object.material.map?.dispose();
          material.dispose();
        });
      });
      this.sceneRoot.remove(child);
    }
  }

  private frameCamera(scene: SceneData): void {
    const aspect = Math.max(this.canvas.clientWidth, 1) / Math.max(this.canvas.clientHeight, 1);
    const frame = orthographicFrame(scene.bounds, aspect);
    this.camera.left = -frame.width / 2;
    this.camera.right = frame.width / 2;
    this.camera.top = frame.height / 2;
    this.camera.bottom = -frame.height / 2;
    this.camera.position.set(frame.centerX, frame.centerY, 100);
    this.camera.lookAt(frame.centerX, frame.centerY, 0);
    this.camera.updateProjectionMatrix();
    this.scaleLabels();
  }

  private addGround(scene: SceneData): void {
    if (scene.groundY === null) return;
    const geometry = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(scene.bounds.xMin, scene.groundY, -0.1),
      new THREE.Vector3(scene.bounds.xMax, scene.groundY, -0.1),
    ]);
    this.sceneRoot.add(new THREE.Line(geometry, new THREE.LineBasicMaterial({ color: '#31536A' })));
  }

  private createEntity(entity: Entity): THREE.Object3D {
    const material = new THREE.MeshBasicMaterial({ color: entity.color });
    let object: THREE.Object3D;
    if (entity.shape === 'sphere') object = new THREE.Mesh(new THREE.CircleGeometry(entity.size, 48), material);
    else if (entity.shape === 'box') object = new THREE.Mesh(new THREE.PlaneGeometry(entity.size, entity.height ?? entity.size), material);
    else if (entity.shape === 'cylinder') {
      object = new THREE.Mesh(new THREE.CircleGeometry(entity.size, 48), material);
      object.scale.y = (entity.height ?? entity.size * 2) / (entity.size * 2);
    }
    else if (entity.shape === 'line' || entity.shape === 'polyline') {
      const geometry = new THREE.BufferGeometry().setFromPoints((entity.points ?? []).map(toVector));
      object = new THREE.Line(geometry, new THREE.LineBasicMaterial({ color: entity.color, depthTest: false }));
    } else object = this.createTextSprite(entity.label || entity.id, entity.color);
    if (entity.shape !== 'text' && entity.label) {
      const label = this.createTextSprite(entity.label, entity.color);
      label.position.set(entity.size * 1.2, entity.size * 1.7, 0.2);
      object.add(label);
    }
    return object;
  }

  private createTextSprite(text: string, color: string): THREE.Sprite {
    const canvas = document.createElement('canvas');
    canvas.width = 768;
    canvas.height = 128;
    const context = canvas.getContext('2d')!;
    context.font = '600 42px system-ui';
    context.fillStyle = '#07131FCC';
    context.roundRect(8, 8, 752, 112, 28);
    context.fill();
    context.fillStyle = readableLabelColor(color);
    context.fillText(text, 34, 79, 700);
    const texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, transparent: true, depthTest: false }));
    sprite.userData.diagramLabel = true;
    sprite.renderOrder = 10;
    return sprite;
  }

  private scaleLabels(): void {
    const height = worldUnitsForPixels(this.camera.top - this.camera.bottom, this.canvas.clientHeight, 48);
    this.sceneRoot.traverse((object) => {
      if (object.userData.diagramLabel) object.scale.set(height * 6, height, 1);
    });
  }

  private addTrail(entity: Entity, scene: SceneData): void {
    const points = Array.from({ length: 81 }, (_, index) => toVector(positionAt(entity, scene.duration * index / 80, scene.groundY)));
    const trail = new THREE.Line(new THREE.BufferGeometry().setFromPoints(points), new THREE.LineBasicMaterial({ color: entity.color, transparent: true, opacity: 0.34 }));
    this.sceneRoot.add(trail);
  }
}

function toVector(value: Vector3Data): THREE.Vector3 {
  return new THREE.Vector3(value.x, value.y, value.z ?? 0);
}

