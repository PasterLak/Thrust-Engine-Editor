in vec2 corner;
in vec2 at;
flat in vec4 ink;
flat in vec4 traits;
uniform sampler2D picture;
uniform sampler2D letters;
uniform vec2 light;
uniform vec4 lamp_places[32];
uniform vec4 lamp_colors[32];
in vec2 spot;
out vec4 result;

float inside(float away) {
    return clamp(0.5 - away / max(fwidth(away), 1e-6), 0.0, 1.0);
}

vec3 lit() {
    vec3 sum = vec3(light.x);
    for (int lamp = 0; lamp < int(light.y); lamp++) {
        float near = clamp(1.0 - distance(spot, lamp_places[lamp].xy) / lamp_places[lamp].z, 0.0, 1.0);
        sum += lamp_colors[lamp].rgb * near * near;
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
        cover = inside(max(abs(corner.x) * 2.0 + corner.y - 1.0, -1.0 - corner.y));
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
