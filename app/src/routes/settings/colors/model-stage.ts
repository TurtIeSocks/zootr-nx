import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { drop, frame, type Model, merge } from "./model-mesh";

/** Turns, in radians a second, while nobody drags. */
const TURN = 0.6;

/** What the view draws into, for as long as it's open. */
export interface Stage {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  controls: OrbitControls;
  /** The model drawn, once one has loaded. */
  shown: Model | null;
}

/** A turning stage in `el`, lit by the sky and one light. A drag stops
 * the turning and tells `onStop`. Returns it and how to take it down. */
export function stage(
  el: HTMLElement,
  onStop: () => void,
): [Stage, () => void] {
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(window.devicePixelRatio);
  el.appendChild(renderer.domElement);
  const scene = new THREE.Scene();
  scene.add(new THREE.HemisphereLight(0xffffff, 0x404050, 1.6));
  const sun = new THREE.DirectionalLight(0xffffff, 1.8);
  sun.position.set(1, 2, 3);
  scene.add(sun);
  const camera = new THREE.PerspectiveCamera(35, 1, 0.01, 100);
  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.enablePan = false;
  controls.autoRotate = true;
  controls.autoRotateSpeed = (TURN * 60) / (2 * Math.PI);
  controls.addEventListener("start", () => {
    controls.autoRotate = false;
    onStop();
  });
  const size = () => {
    const { clientWidth: w, clientHeight: h } = el;
    renderer.setSize(w, h);
    camera.aspect = w / h || 1;
    camera.updateProjectionMatrix();
  };
  size();
  const watch = new ResizeObserver(size);
  watch.observe(el);
  renderer.setAnimationLoop(() => {
    controls.update();
    renderer.render(scene, camera);
  });
  const s: Stage = { scene, camera, controls, shown: null };
  return [
    s,
    () => {
      renderer.setAnimationLoop(null);
      watch.disconnect();
      controls.dispose();
      if (s.shown) drop(s.shown);
      renderer.dispose();
      renderer.domElement.remove();
    },
  ];
}

/** `next` on `s`: drawn into the model shown where they share shapes, so
 * Link stays put and only the gear changes, or framed afresh. */
export function show(s: Stage, next: Model): Model {
  const kept = s.shown && merge(s.shown, next);
  if (kept) {
    s.shown = kept;
    return kept;
  }
  if (s.shown) {
    s.scene.remove(s.shown.group);
    drop(s.shown);
  }
  s.scene.add(next.group);
  s.shown = next;
  s.controls.target.copy(frame(next.group, s.camera));
  s.controls.update();
  return next;
}
