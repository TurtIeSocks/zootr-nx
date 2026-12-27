import * as THREE from "three";

/** How the ground is colored, in the order the shader counts them. */
export const LOOKS = ["art", "height", "slope"] as const;
export type GroundLook = (typeof LOOKS)[number];

const PLACE = `
varying vec3 w;
void main() {
  w = position;
  gl_Position = projectionMatrix * viewMatrix * vec4(position, 1.);
}`;

/** The same, for what has pictures of its own: where on which. */
const PLACE_SKIN = `
attribute float paint;
varying vec3 w;
varying vec2 st;
varying float which;
void main() {
  w = position;
  st = uv;
  which = paint;
  gl_Position = projectionMatrix * viewMatrix * vec4(position, 1.);
}`;

/** The most floors a dungeon has. */
export const FLOORS = 12;

/** What's hidden: over the cut, not on the floor shown alone, or a hill
 * outside the map. A floor goes from its base up, and further down where its
 * picture draws ground that none under it does: a room's pits are on its
 * own floor's map. Only what's within its plan is on it: a tall room under
 * it reaches up here too, and the walls of one over it down here. */
const HIDE = `
varying vec3 w;
uniform sampler2D mask, art, plans;
uniform vec4 frame, planFrame;
uniform float cut, base, alone, masked, hasArt, floors, planned;
uniform float tops[FLOORS];
vec2 on() { return (w.xz - frame.xy) / frame.zw; }
bool outside(vec2 uv) { return any(greaterThan(abs(uv - .5), vec2(.5))); }
/** Which of the dungeon's floors height y is on, from 0. */
float level(float y) {
  float at = 0.;
  for (int i = 0; i < FLOORS; i++) if (y >= tops[i]) at += 1.;
  return min(at, floors - 1.);
}
/** Where uv is on floor at's picture, of those one under the other. */
vec2 spot(vec2 uv, float at) {
  return vec2(uv.x, (at + clamp(uv.y, .001, .999)) / floors);
}
/** Whether floor at's picture draws ground here, a little blurred: rooms
 * have a thin gap between them. */
bool drawn(float at) { return textureLod(art, spot(on(), at), 3.).a > .3; }
/** Whether it draws any within a few m. */
bool near(float at) { return textureLod(art, spot(on(), at), 6.).a > .02; }
bool pit() {
  if (hasArt < .5 || alone < 1. || !drawn(alone)) return false;
  for (float at = level(w.y); at < alone; at += 1.) if (near(at)) return false;
  return true;
}
float steep() {
  vec3 n = normalize(cross(dFdx(w), dFdy(w)));
  return degrees(acos(clamp(abs(n.y), 0., 1.)));
}
/** Whether this is within floor at's plan: its own frame, for a boss's room
 * past the picture's. */
bool within(float at) {
  vec2 uv = (w.xz - planFrame.xy) / planFrame.zw;
  return planned < .5 || !outside(uv) && texture2D(plans, spot(uv, at)).r > .5;
}
bool elsewhere() {
  return w.y > cut || w.y < base && !pit() || alone > -.5 && !within(alone);
}
void hide() {
  if (elsewhere()) discard;
  if (masked < .5) return;
  if (outside(on()) || texture2D(mask, on()).a < .5) discard;
}`.replaceAll("FLOORS", `${FLOORS}`);

/** Ground in front of Link, seen through: what's within SHOWS of him on the
 * picture (as a share of how far off he is) and nearer than he is, but not
 * the floor he stands on or one below. Every fourth dot of it stays. */
const THROUGH = `
uniform vec3 link;
uniform float shows;
bool before() {
  if (shows < .5) return false;
  if (w.y < link.y + .4 && abs(normalize(cross(dFdx(w), dFdy(w))).y) > .6) return false;
  vec3 to = link + vec3(0., .8, 0.) - cameraPosition, on = w - cameraPosition;
  float far = length(to), along = dot(on, to) / far;
  if (along > far - .8) return false;
  return length(on - to / far * along) < along * SHOWS;
}`.replace("SHOWS", "0.12");

const GROUND = `${HIDE}${THROUGH}
uniform sampler2D top, wet, under;
uniform float look, lines, depths, swims, steepest;
uniform vec2 range;
#ifdef SKIN
uniform sampler2DArray skins;
varying vec2 st;
varying float which;
#endif
/** The floor whose picture draws this ground: its height's, or else the next
 * over it. One only under it draws what this is the ceiling of. */
float painter() {
  float own = level(w.y);
  if (floors < 2. || drawn(own)) return own;
  for (float at = own + 1.; at < floors; at += 1.) if (drawn(at)) return at;
  return own;
}
/** The art here. */
vec4 painted(vec2 uv) {
  vec2 one = vec2(1., 1. / floors);
  return textureGrad(art, spot(uv, painter()), dFdx(uv) * one, dFdy(uv) * one);
}
vec3 ramp(float t) {
  t = clamp(t, 0., 1.) * 4.;
  vec3 a = vec3(.10, .30, .36), b = vec3(.24, .52, .36), c = vec3(.80, .74, .42);
  vec3 d = vec3(.70, .42, .26), e = vec3(.95, .93, .90);
  return t < 1. ? mix(a, b, t) : t < 2. ? mix(b, c, t - 1.) : t < 3. ? mix(c, d, t - 2.) : mix(d, e, t - 3.);
}
float line(float every, float wide) {
  float v = w.y / every;
  float f = abs(fract(v - .5) - .5) / max(fwidth(v), 1e-5);
  return 1. - smoothstep(wide - .5, wide + .5, f);
}
/** Whether this ground lies in a water: how high it is, and how deep. */
bool lies(vec2 water) {
  float d = water.r - w.y;
  return d > .03 && d < water.g;
}
void main() {
  hide();
#ifdef SKIN
  vec4 skin = texture(skins, vec3(st, floor(which + .5)));
  if (skin.a < .5) discard;
#endif
  if (before() && mod(floor(gl_FragCoord.x / 2.) + 2. * floor(gl_FragCoord.y / 2.), 4.) > .5) discard;
  vec3 n = normalize(cross(dFdx(w), dFdy(w)));
  float up = abs(n.y), slope = steep();
  vec2 uv = on(), down = vec2(uv.x, 1. - uv.y);
  bool off = outside(uv);
  vec3 rock = vec3(.36, .33, .30), bare = vec3(.30, .33, .28), c;
#ifdef SKIN
  rock = bare = skin.rgb;
#endif
  if (look < .5) {
    vec4 t = off ? vec4(0.) : painted(uv);
    vec3 floor_ = mix(bare, t.rgb, t.a);
    // What covers a dungeon's floor is its ceiling, which has no picture.
    bool covered = off && planned < .5 || floors < 2. && texture2D(top, down).r - w.y > 1.;
    c = hasArt < .5 ? mix(rock, vec3(.42, .42, .38), smoothstep(.45, .75, up))
      : covered ? rock : mix(rock, floor_, smoothstep(.45, .75, up));
  } else if (look < 1.5) {
    c = ramp((w.y - range.x) / max(range.y - range.x, 1.));
  } else {
    c = slope < 15. ? vec3(.33, .55, .42) : slope < 30. ? vec3(.72, .70, .38)
      : slope < steepest ? vec3(.85, .50, .24) : vec3(.55, .20, .22);
  }
  vec2 one = texture2D(wet, down).rg, two = texture2D(under, down).rg;
  float d = lies(one) ? one.r - w.y : lies(two) ? two.r - w.y : 0.;
  if (depths > .5 && !off && d > 0.) {
    vec3 deep = mix(vec3(.035, .13, .50), vec3(.012, .02, .14), clamp((d - swims) / 6., 0., 1.));
    c = mix(c, d < swims ? vec3(.30, .78, .74) : deep, .8);
  }
  if (lines > .5 && up > .2) {
    float far = fwidth(w.y);
    c = mix(c, vec3(.05, .04, .03), line(1., .6) * .38 * (1. - smoothstep(.25, .6, far)));
    c = mix(c, vec3(.03, .02, .01), line(5., 1.) * .7 * (1. - smoothstep(1.2, 3., far)));
  }
  float light = .42 + .30 * (n.y * .5 + .5) + .62 * max(dot(n, normalize(vec3(-.45, .8, -.4))), 0.);
  gl_FragColor = vec4(c * light, 1.);
  #include <colorspace_fragment>
}`;

/** A sheet of water goes on under the rock round its room. */
const WATER = `${HIDE}
void main() {
  hide();
  bool room = false;
  for (float at = 0.; at < floors; at += 1.) room = room || within(at);
  if (!room) discard;
  gl_FragColor = vec4(.35, .70, .90, .12);
  #include <colorspace_fragment>
}`;

const UNSEEN = `${HIDE}
void main() {
  if (elsewhere()) discard;
  vec3 g = abs(fract(w / 2.) - .5);
  gl_FragColor = vec4(1., .30, .45, min(min(g.x, g.y), g.z) < .04 ? .45 : .12);
  #include <colorspace_fragment>
}`;

/** Where each part of the picture is and how steep. */
const WHERE = `${HIDE}${THROUGH}
void main() { hide(); if (before()) discard; gl_FragColor = vec4(w, steep()); }`;

/** How high it is, seen from above. */
const HIGH = `${HIDE}
void main() { hide(); gl_FragColor = vec4(w.y, 0., 0., 1.); }`;

/** How high the water is seen from above, and how deep under that. */
const WET_PLACE = `
attribute float deep;
varying vec2 water;
void main() {
  water = vec2(position.y, deep);
  gl_Position = projectionMatrix * viewMatrix * vec4(position, 1.);
}`;
const WET = `
varying vec2 water;
void main() { gl_FragColor = vec4(water, 0., 1.); }`;

/** The next water down from the highest: a wide one can lie over a room's. */
const UNDER = `
uniform sampler2D wet;
varying vec2 water;
void main() {
  vec4 over = texelFetch(wet, ivec2(gl_FragCoord.xy), 0);
  if (over.a > .5 && water.r > over.r - .01) discard;
  gl_FragColor = vec4(water, 0., 1.);
}`;

/** What the 3D map draws with, and what its shaders are told. */
export function materials() {
  const uniforms = {
    /** The map's art, and where it reaches, a few m grown. */
    art: { value: null as THREE.Texture | null },
    mask: { value: null as THREE.Texture | null },
    hasArt: { value: 0 },
    /** How many floors it holds, and how high each goes. */
    floors: { value: 1 },
    tops: { value: new Array<number>(FLOORS).fill(Number.MAX_VALUE) },
    /** Hills outside the map are hidden. */
    masked: { value: 0 },
    /** The ground's and the water's heights, seen from above. */
    top: { value: null as THREE.Texture | null },
    wet: { value: null as THREE.Texture | null },
    under: { value: null as THREE.Texture | null },
    frame: { value: new THREE.Vector4(0, 0, 1, 1) },
    range: { value: new THREE.Vector2(0, 1) },
    look: { value: 0 },
    lines: { value: 1 },
    depths: { value: 1 },
    swims: { value: 0 },
    steepest: { value: 0 },
    /** The walls' own pictures, one on the other. */
    skins: { value: null as THREE.Texture | null },
    cut: { value: Number.MAX_VALUE },
    /** Where the floor shown alone starts, and which it is, from 0: -1 for
     * all of them. */
    base: { value: -Number.MAX_VALUE },
    alone: { value: -1 },
    /** Where each floor is, one under the other, for a dungeon. */
    plans: { value: null as THREE.Texture | null },
    planned: { value: 0 },
    planFrame: { value: new THREE.Vector4(0, 0, 1, 1) },
    /** Where Link stands, and whether the ground before him is seen
     * through. */
    link: { value: new THREE.Vector3() },
    shows: { value: 0 },
  };
  const made = (
    fragmentShader: string,
    more: THREE.ShaderMaterialParameters = {},
  ) =>
    new THREE.ShaderMaterial({
      uniforms,
      vertexShader: PLACE,
      fragmentShader,
      ...more,
    });
  const clear = {
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
  };
  // What's read back or read from isn't a color to blend.
  const read = { blending: THREE.NoBlending };
  const wet = { ...read, vertexShader: WET_PLACE, side: THREE.DoubleSide };
  return {
    uniforms,
    ground: made(GROUND),
    skin: made(GROUND, { vertexShader: PLACE_SKIN, defines: { SKIN: 1 } }),
    water: made(WATER, clear),
    unseen: made(UNSEEN, clear),
    where: made(WHERE, read),
    high: made(HIGH, read),
    wet: made(WET, wet),
    under: made(UNDER, wet),
  };
}

export type Materials = ReturnType<typeof materials>;
