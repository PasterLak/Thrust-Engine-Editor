#version 330 core
in vec2 part;
out vec4 result;
uniform vec4 knobs[200];
uniform int chosen;
uniform int shape;
uniform vec4 camera;
uniform float time;

struct Dress {
    vec3 place;
    vec3 view;
    vec2 uv;
    float time;
    float away;
    vec3 normal;
    vec3 color;
    vec3 glow;
    float roughness;
    float metal;
    float shade;
};

float saturate(float x) {
    return clamp(x, 0.0, 1.0);
}

float ramp(float from, float to, float value) {
    float t = saturate((value - from) / (to - from));
    return t * t * (3.0 - 2.0 * t);
}

float hash21(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float valueNoise(vec2 p) {
    vec2 cell = floor(p);
    vec2 f = p - cell;
    f = f * f * (3.0 - 2.0 * f);
    float low = mix(hash21(cell), hash21(cell + vec2(1.0, 0.0)), f.x);
    float high = mix(hash21(cell + vec2(0.0, 1.0)), hash21(cell + vec2(1.0)), f.x);
    return mix(low, high, f.y);
}

float fbm(vec2 p) {
    return valueNoise(p) * 0.57 + valueNoise(p * 2.03 + 17.0) * 0.29 + valueNoise(p * 4.01 + 5.0) * 0.14;
}

#line 1
//SOURCE
#line 60
vec3 skyAt(vec3 way, float blur) {
    float up = way.y * 0.5 + 0.5;
    vec3 sky = mix(vec3(0.16, 0.15, 0.14), vec3(0.42, 0.55, 0.8), ramp(0.35 - blur * 0.3, 0.6 + blur * 0.4, up));
    float lamp = max(dot(way, normalize(vec3(-0.5, 0.65, 0.6))), 0.0);
    return sky + vec3(1.0, 0.92, 0.8) * pow(lamp, mix(60.0, 3.0, blur)) * mix(2.5, 0.25, blur);
}

vec3 lit(Dress dress) {
    vec3 normal = normalize(dress.normal);
    vec3 view = normalize(dress.view);
    vec3 sun = normalize(vec3(-0.45, 0.75, 0.55));
    vec3 middle = normalize(sun + view);
    float rough = clamp(dress.roughness, 0.03, 1.0);
    float a = rough * rough;
    float toward = max(dot(normal, sun), 0.0);
    float seen = max(dot(normal, view), 0.02);
    float h = max(dot(normal, middle), 0.0);
    float spread = h * h * (a * a - 1.0) + 1.0;
    float shine = min(a * a / (3.14159 * spread * spread) * 0.25 / mix(toward * seen + 0.05, 1.0, a), 40.0);
    vec3 base = mix(vec3(0.04), dress.color, dress.metal);
    vec3 fresnel = base + (max(vec3(1.0 - rough), base) - base) * pow(1.0 - seen, 5.0);
    vec3 matte = dress.color * (1.0 - dress.metal);
    vec3 color = (matte + fresnel * shine) * toward * vec3(2.2, 2.05, 1.85);
    color += matte * skyAt(normal, 1.0) * 0.75 * dress.shade;
    color += fresnel * skyAt(reflect(-view, normal), rough) * dress.shade;
    return color + dress.glow;
}

vec3 onScreen(vec3 color) {
    color = max(color, vec3(0.0));
    color = color * (2.51 * color + 0.03) / (color * (2.43 * color + 0.59) + 0.14);
    return pow(clamp(color, 0.0, 1.0), vec3(1.0 / 2.2));
}

vec3 turned(vec3 p) {
    float s = sin(camera.y), c = cos(camera.y);
    p = vec3(p.x, c * p.y - s * p.z, s * p.y + c * p.z);
    s = sin(camera.x);
    c = cos(camera.x);
    return vec3(c * p.x + s * p.z, p.y, c * p.z - s * p.x);
}

bool strike(vec3 from, vec3 way, out vec3 place, out vec3 normal, out vec2 uv) {
    place = vec3(0.0);
    normal = vec3(0.0, 1.0, 0.0);
    uv = vec2(0.0);
    if (shape == 1) {
        float b = dot(from, way);
        float d = b * b - dot(from, from) + 1.0;
        if (d < 0.0) {
            return false;
        }
        place = from + way * (-b - sqrt(d));
        normal = normalize(place);
        uv = vec2(atan(normal.z, normal.x) * 0.1591549 + 0.5, 0.5 - asin(clamp(normal.y, -1.0, 1.0)) * 0.3183099);
        return true;
    }
    if (shape == 2) {
        vec3 half3 = vec3(0.8);
        vec3 over = 1.0 / (way + vec3(0.0000001));
        vec3 near = -from * over - abs(over) * half3;
        vec3 far = -from * over + abs(over) * half3;
        float first = max(near.x, max(near.y, near.z));
        if (first > min(far.x, min(far.y, far.z)) || first < 0.0) {
            return false;
        }
        place = from + way * first;
        normal = near.x == first ? vec3(-sign(way.x), 0.0, 0.0)
            : (near.y == first ? vec3(0.0, -sign(way.y), 0.0) : vec3(0.0, 0.0, -sign(way.z)));
        uv = abs(normal.y) > 0.5 ? place.xz : (abs(normal.x) > 0.5 ? place.zy : place.xy);
        uv = uv / 1.6 + 0.5;
        return true;
    }
    float t = -from.y / way.y;
    place = from + way * t;
    uv = place.xz * 0.5 + 0.5;
    return t > 0.0 && max(abs(place.x), abs(place.z)) < 1.3;
}

void main() {
    vec2 at = (part * 2.0 - 1.0) * vec2(camera.w, 1.0);
    Dress dress;
    dress.time = time;
    dress.away = 3.0;
    dress.color = vec3(0.8);
    dress.glow = vec3(0.0);
    dress.roughness = 0.5;
    dress.metal = 0.0;
    dress.shade = 1.0;
    vec3 ground = mix(vec3(0.052, 0.056, 0.066), vec3(0.11, 0.12, 0.14), part.y);
    if (shape == 0) {
        dress.place = vec3(at, 0.0);
        dress.normal = vec3(0.0, 0.0, 1.0);
        dress.view = vec3(0.0, 0.0, 1.0);
        dress.uv = part;
        vec4 seen = lookAt(dress, chosen);
        result = vec4(seen.a > 0.5 ? pow(clamp(seen.rgb, 0.0, 1.0), vec3(1.0 / 2.2)) : clamp(seen.rgb, 0.0, 1.0), 1.0);
        return;
    }
    vec3 total = vec3(0.0);
    int rays = chosen < 0 ? 4 : 1;
    for (int i = 0; i < rays; i++) {
        vec2 shift = rays == 1 ? vec2(0.0) : vec2(float(i & 1) - 0.5, float(i >> 1) - 0.5) * fwidth(at) * 0.5;
        vec3 way = turned(normalize(vec3((at + shift) * 0.36, -1.0)));
        vec3 from = turned(vec3(0.0, 0.0, camera.z));
        vec3 color = ground;
        if (strike(from, way, dress.place, dress.normal, dress.uv)) {
            dress.view = -way;
            dress.away = distance(from, dress.place);
            dress.color = vec3(0.8);
            dress.glow = vec3(0.0);
            dress.roughness = 0.5;
            dress.metal = 0.0;
            dress.shade = 1.0;
            vec4 seen = lookAt(dress, chosen);
            color = seen.a > 0.5 ? pow(clamp(seen.rgb, 0.0, 1.0), vec3(1.0 / 2.2)) : clamp(seen.rgb, 0.0, 1.0);
            if (chosen < 0) {
                color = onScreen(lit(dress));
            }
        }
        total += color;
    }
    result = vec4(total / float(rays), 1.0);
}
