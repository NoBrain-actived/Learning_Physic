import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { validSnapshot } from './video-state';

/** A live SVG texture on a shallow board, never inferred spatial geometry. */
export class VideoDepth {
  private renderer: THREE.WebGLRenderer;
  private scene = new THREE.Scene();
  private camera = new THREE.PerspectiveCamera(35, 16 / 9, .1, 100);
  private controls: OrbitControls;
  private surface = document.createElement('canvas');
  private texture: THREE.CanvasTexture;
  private geometry = new THREE.BoxGeometry(12.8, 7.2, .16);
  private materials: THREE.Material[];
  private active = false;
  private disposed = false;
  private drawing = false;
  private generation = 0;
  private image: HTMLImageElement | null = null;
  private imageUrl = '';
  private observer: ResizeObserver;
  private animation = 0;
  constructor(private canvas: HTMLCanvasElement, private failed: () => void) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: false });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.setClearColor('#07131f');
    this.surface.width = 1280; this.surface.height = 720;
    this.texture = new THREE.CanvasTexture(this.surface);
    this.texture.colorSpace = THREE.SRGBColorSpace;
    this.texture.anisotropy = Math.min(8, this.renderer.capabilities.getMaxAnisotropy());
    this.materials = Array.from({ length: 6 }, (_, i) => i === 4
      ? new THREE.MeshBasicMaterial({ map: this.texture })
      : new THREE.MeshStandardMaterial({ color: '#31536a', roughness: .5, metalness: .15 }));
    this.scene.add(new THREE.Mesh(this.geometry, this.materials));
    this.scene.add(new THREE.HemisphereLight('#e8f4f8', '#142c46', 2));
    const light = new THREE.DirectionalLight('#fff4de', 3); light.position.set(5, 8, 10); this.scene.add(light);
    this.camera.position.set(4, 2, 19);
    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.enablePan = false; this.controls.enableDamping = true;
    this.controls.minDistance = 12; this.controls.maxDistance = 35;
    this.controls.minAzimuthAngle = -1.1; this.controls.maxAzimuthAngle = 1.1;
    this.controls.minPolarAngle = .55; this.controls.maxPolarAngle = 2.5;
    this.controls.update();
    this.observer = new ResizeObserver(() => this.resize()); this.observer.observe(canvas.parentElement!);
    canvas.addEventListener('webglcontextlost', this.contextLost);
    this.resize();
  }
  private contextLost = (event: Event): void => { event.preventDefault(); this.setActive(false); this.failed(); };
  private resize(): void {
    const parent = this.canvas.parentElement!; const width = Math.max(1, parent.clientWidth), height = Math.max(1, parent.clientHeight);
    this.renderer.setSize(width, height, false); this.camera.aspect = width / height;
    this.camera.position.z = Math.max(19, 8 / this.camera.aspect / Math.tan(35 * Math.PI / 360));
    this.camera.updateProjectionMatrix();
  }
  setActive(active: boolean): void {
    this.active = active && !this.disposed;
    cancelAnimationFrame(this.animation);
    if (!this.active) { this.generation++; this.clearImage(); return; }
    this.resize(); this.draw();
  }
  private draw = (): void => {
    if (!this.active || this.disposed) return;
    this.controls.update(); this.renderer.render(this.scene, this.camera);
    this.animation = requestAnimationFrame(this.draw);
  };
  private clearImage(): void {
    if (this.image) { this.image.onload = null; this.image.onerror = null; this.image.src = ''; this.image = null; }
    if (this.imageUrl) URL.revokeObjectURL(this.imageUrl);
    this.imageUrl = ''; this.drawing = false;
  }
  snapshot(svg: unknown): void {
    if (!this.active || this.drawing || !validSnapshot(svg)) return;
    this.drawing = true; const version = this.generation;
    const image = new Image(); this.image = image;
    this.imageUrl = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
    image.onload = () => {
      if (this.active && version === this.generation) {
        try {
          const context = this.surface.getContext('2d'); if (!context) throw new Error('Canvas unavailable');
          context.fillStyle = '#f8fafc'; context.fillRect(0, 0, 1280, 720);
          context.drawImage(image, 0, 0, 1280, 720); this.texture.needsUpdate = true;
        } catch { this.failed(); }
      }
      this.clearImage();
    };
    image.onerror = () => { this.clearImage(); if (this.active) this.failed(); };
    image.src = this.imageUrl;
  }
  dispose(): void {
    if (this.disposed) return;
    this.setActive(false); this.disposed = true; this.observer.disconnect();
    this.canvas.removeEventListener('webglcontextlost', this.contextLost);
    this.controls.dispose(); this.texture.dispose(); this.geometry.dispose();
    this.materials.forEach(material => material.dispose()); this.renderer.dispose();
  }
}
