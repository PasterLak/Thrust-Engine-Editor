in vec2 corner;
in vec2 at;
flat in vec4 ink;
flat in vec4 traits;
uniform sampler2D picture;
uniform sampler2D letters;
uniform highp sampler2D shade;
uniform vec2 light;
uniform vec4 lamp_places[32];
uniform vec4 lamp_colors[32];
in vec2 spot;
out vec4 result;

float inside(float away) {
    return clamp(0.5 - away / max(fwidth(away), 1e-6), 0.0, 1.0);
}

float open(int lamp, float at, float far) {
    float whole = floor(at);
    int first = int(whole);
    float one = texelFetch(shade, ivec2((first + 2048) % 1024, lamp), 0).r;
    float two = texelFetch(shade, ivec2((first + 2049) % 1024, lamp), 0).r;
    return mix(step(far, one), step(far, two), at - whole);
}

float seen(int lamp) {
    vec2 way = spot - lamp_places[lamp].xy;
    float far = length(way);
    if (lamp_places[lamp].w < 0.5 || far < 1e-4) {
        return 1.0;
    }
    float at = atan(way.y, way.x) * 162.97466 - 0.5;
    float sum = 0.0;
    for (int tap = 0; tap < 4; tap++) {
        sum += open(lamp, at + (float(tap) - 1.5) * 1.4, far);
    }
    return sum * 0.25;
}

vec3 lit() {
    vec3 sum = vec3(light.x);
    for (int lamp = 0; lamp < int(light.y); lamp++) {
        float near = clamp(1.0 - distance(spot, lamp_places[lamp].xy) / lamp_places[lamp].z, 0.0, 1.0);
        if (near > 0.0) {
            sum += lamp_colors[lamp].rgb * near * near * seen(lamp);
        }
    }
    return min(sum, vec3(1.6));
}

void main() {
    float cover = 1.0;
    vec4 paint = vec4(ink.rgb * ink.a, ink.a);
    int kind = int(traits.x + 0.5);
    bool bright = kind > 15;
    kind = kind & 15;
    if (kind == 1) {
        cover = inside(length(corner) - 1.0);
    } else if (kind == 2) {
        int inner = int(traits.y + 0.5);
        vec3 sides = vec3(-1.0 - corner.y, corner.x * 2.0 + corner.y - 1.0, corner.y - corner.x * 2.0 - 1.0);
        float outer = -1e3;
        for (int side = 0; side < 3; side++) {
            if (((inner >> side) & 1) == 0) {
                outer = max(outer, sides[side]);
            } else if (sides[side] > 1e-4) {
                cover = 0.0;
            }
        }
        cover *= inside(outer);
    } else if (kind == 3) {
        paint = texture(picture, at) * vec4(ink.rgb * ink.a, ink.a);
    } else if (kind == 4) {
        cover = texture(letters, at).r;
    } else if (kind == 5) {
        vec2 size = traits.zw;
        vec2 away = abs(corner) * size - size + traits.y;
        cover = inside(length(max(away, 0.0)) + min(max(away.x, away.y), 0.0) - traits.y);
    }
    if (!bright && light.x < 1.0) {
        paint.rgb *= lit();
    }
    result = paint * cover;
}
