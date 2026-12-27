#version 330 core
in vec2 at;
in vec2 part;
flat in vec4 v_rect;
flat in vec4 v_extra;
flat in vec4 v_shape;
flat in vec4 v_clip;
flat in vec4 v_color;
uniform sampler2D letters;
uniform sampler2D picture;
uniform sampler2D sheet;
uniform sampler2D baked;
out vec4 result;

float rounded(vec2 point, vec2 halfSize, float radius) {
    vec2 q = abs(point) - halfSize + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

float segment(vec2 point, vec2 a, vec2 b) {
    vec2 way = b - a;
    float part = clamp(dot(point - a, way) / max(dot(way, way), 1e-6), 0.0, 1.0);
    return length(point - a - way * part);
}

float edge(vec2 point, vec2 a, vec2 b) {
    vec2 way = normalize(b - a);
    return dot(point - a, vec2(way.y, -way.x));
}

void main() {
    if (any(lessThan(at, v_clip.xy)) || any(greaterThanEqual(at, v_clip.zw))) {
        discard;
    }
    vec4 color = v_color;
    float cover = 1.0;
    int kind = int(v_shape.x + 0.5);
    if (kind == 0) {
        vec2 halfSize = (v_rect.zw - v_rect.xy) * 0.5;
        float radius = min(v_shape.y, min(halfSize.x, halfSize.y));
        float away = rounded(at - (v_rect.xy + v_rect.zw) * 0.5, halfSize, radius);
        if (v_shape.w > 0.0) {
            float depth = clamp(-away / v_shape.w, 0.0, 1.0);
            cover = depth * depth * (3.0 - 2.0 * depth);
        } else {
            cover = clamp(0.5 - away, 0.0, 1.0);
            if (v_shape.z > 0.0) {
                cover *= clamp(away + v_shape.z + 0.5, 0.0, 1.0);
            }
        }
    } else if (kind == 1) {
        cover = texelFetch(letters, ivec2(mix(v_extra.xy, v_extra.zw, part)), 0).r;
    } else if (kind == 2) {
        cover = clamp(v_shape.y + 0.5 - segment(at, v_extra.xy, v_extra.zw), 0.0, 1.0);
    } else if (kind == 3) {
        vec2 a = v_extra.xy;
        vec2 b = v_extra.zw;
        vec2 c = v_shape.zw;
        float turn = sign((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
        float away = max(edge(at, a, b) * turn, max(edge(at, b, c) * turn, edge(at, c, a) * turn));
        cover = clamp(0.5 - away, 0.0, 1.0);
    } else if (kind == 5) {
        color = texture(sheet, mix(v_extra.xy, v_extra.zw, part));
    } else if (kind == 6) {
        color = vec4(texture(baked, mix(v_extra.xy, v_extra.zw, part)).rgb, 1.0);
        vec2 halfSize = (v_rect.zw - v_rect.xy) * 0.5;
        cover = clamp(0.5 - rounded(at - (v_rect.xy + v_rect.zw) * 0.5, halfSize, v_shape.y), 0.0, 1.0);
    } else {
        color = vec4(texture(picture, part).rgb, 1.0);
    }
    float alpha = color.a * cover;
    result = vec4(color.rgb * alpha, alpha);
}
