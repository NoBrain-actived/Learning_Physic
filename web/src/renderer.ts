import * as THREE from 'three';
import { positionAt } from './physics';
import type { Entity, PhysicsResponse, SceneData, Vector3Data } from './types';

export class PhysicsRenderer {
  readonly canvas: HTMLCanvasElement;
  private readonly renderer: THREE.WebGLRenderer;
  private readonly world = new THREE.Scene();
  private readonly camera = new THREE.PerspectiveCamera(32, 1, 0.01, 2000);
  private readonly sceneRoot = new THREE.Group();
  private readonly meshes = new Map<string, THREE.Object3D>();
  private scene: SceneData | null = null;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: false, powerPreference: 'high-performance' });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.08;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.world.background = new THREE.Color('#07131F');
    this.world.fog = new THREE.FogExp2('#07131F', 0.008);
    this.world.add(new THREE.HemisphereLight('#DDF7FF', '#07131F', 2.2));
    const key = new THREE.DirectionalLight('#FFFFFF', 4.2);
    key.position.set(6, 12, 8);
    key.castShadow = true;
    key.shadow.mapSize.set(2048, 2048);
    this.world.add(key, this.sceneRoot);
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
    this.camera.aspect = width / height;
    this.camera.updateProjectionMatrix();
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
        materials.forEach((material) => material.dispose());
      });
      this.sceneRoot.remove(child);
    }
  }

  private frameCamera(scene: SceneData): void {
    const zMin = scene.bounds.zMin ?? -5;
    const zMax = scene.bounds.zMax ?? 5;
    const center = new THREE.Vector3((scene.bounds.xMin + scene.bounds.xMax) / 2, (scene.bounds.yMin + scene.bounds.yMax) / 2, (zMin + zMax) / 2);
    const span = Math.max(scene.bounds.xMax - scene.bounds.xMin, scene.bounds.yMax - scene.bounds.yMin, zMax - zMin);
    this.camera.position.set(center.x + span * 0.72, center.y + span * 0.35, center.z + span * 1.65);
    this.camera.lookAt(center);
    this.camera.near = Math.max(0.01, span / 1000);
    this.camera.far = Math.max(100, span * 10);
    this.camera.updateProjectionMatrix();
  }

  private addGround(scene: SceneData): void {
    if (scene.groundY === null) return;
    const width = scene.bounds.xMax - scene.bounds.xMin;
    const depth = (scene.bounds.zMax ?? 5) - (scene.bounds.zMin ?? -5);
    const ground = new THREE.Mesh(new THREE.PlaneGeometry(width, depth), new THREE.MeshStandardMaterial({ color: '#0E2233', roughness: 0.82, metalness: 0.05 }));
    ground.rotation.x = -Math.PI / 2;
    ground.position.set((scene.bounds.xMin + scene.bounds.xMax) / 2, scene.groundY, 0);
    ground.receiveShadow = true;
    this.sceneRoot.add(ground);
    const grid = new THREE.GridHelper(Math.max(width, depth), 12, '#52D6D3', '#17384D');
    grid.position.y = scene.groundY + 0.006;
    (grid.material as THREE.Material).transparent = true;
    (grid.material as THREE.Material).opacity = 0.42;
    this.sceneRoot.add(grid);
  }

  private createEntity(entity: Entity): THREE.Object3D {
    const material = new THREE.MeshPhysicalMaterial({ color: entity.color, roughness: 0.32, metalness: 0.08, clearcoat: 0.55, clearcoatRoughness: 0.28 });
    let object: THREE.Object3D;
    if (entity.shape === 'sphere') object = new THREE.Mesh(new THREE.SphereGeometry(entity.size, 48, 32), material);
    else if (entity.shape === 'box') object = new THREE.Mesh(new THREE.BoxGeometry(entity.size, entity.height ?? entity.size, entity.size), material);
    else if (entity.shape === 'cylinder') object = new THREE.Mesh(new THREE.CylinderGeometry(entity.size, entity.size, entity.height ?? entity.size * 2, 48), material);
    else if (entity.shape === 'line' || entity.shape === 'polyline') {
      const geometry = new THREE.BufferGeometry().setFromPoints((entity.points ?? []).map(toVector));
      object = new THREE.Line(geometry, new THREE.LineBasicMaterial({ color: entity.color }));
    } else object = this.createTextSprite(entity.label || entity.id, entity.color);
    object.traverse((child) => { child.castShadow = true; child.receiveShadow = true; });
    if (entity.shape !== 'text' && entity.label) {
      const label = this.createTextSprite(entity.label, entity.color);
      label.position.set(entity.size * 1.2, entity.size * 1.7, 0);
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
    context.fillStyle = color;
    context.fillText(text, 34, 79, 700);
    const texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, transparent: true, depthTest: false }));
    sprite.scale.set(3.6, 0.6, 1);
    sprite.renderOrder = 10;
    return sprite;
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

