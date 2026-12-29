import * as THREE from "three";
import { expect, it } from "vitest";
import { frame, type Model } from "@/routes/settings/colors/model-mesh";

/** A model of one box, `eyed` when it's a body with an iris. */
function box(
  size: [number, number, number],
  eyed: boolean,
  name = "Box",
): Model {
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(...size));
  const material = new THREE.MeshLambertMaterial();
  const iris = eyed
    ? { albedo: "FakeIris_Alb", mask: "FakeMask_Gn3", size: 1 }
    : null;
  const head = {
    name,
    albedo: null,
    painted: false,
    iris,
    vertices: 24,
    indices: 36,
  };
  return {
    group: new THREE.Group().add(mesh),
    parts: [{ head, mesh, material }],
  };
}

/** How tall `model` is once framed. */
function height(model: Model) {
  frame(model, new THREE.PerspectiveCamera());
  const bounds = new THREE.Box3().setFromObject(model.group);
  return bounds.getSize(new THREE.Vector3()).y;
}

it("stands a sword the game lays flat on its longest side", () => {
  expect(height(box([0.1, 0.3, 1], false))).toBeCloseTo(1);
});

it("leaves a body as the game has it, though longer than it's tall", () => {
  expect(height(box([0.9, 2.3, 2.7], true))).toBeCloseTo(2.3);
});

it("leaves a dog on its feet, whose eyes are only a shine", () => {
  const dog = box([0.3, 0.6, 1], false, "EyeSpecularFake");
  expect(height(dog)).toBeCloseTo(0.6);
});
