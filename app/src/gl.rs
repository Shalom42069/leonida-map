//! The GPU side: hand-declared EGL / OpenGL ES 3 bindings and the two draw passes
//! (basemap textures, then the display list). No windowing or graphics crate involved.

use std::ffi::{c_char, c_void, CString};

use crate::data::{EAST, NORTH, SOUTH, WEST};
use crate::draw::{Draw, Font, Vertex};
use crate::view::Camera;

type Handle = *mut c_void;

#[cfg_attr(target_os = "android", link(name = "EGL"))]
#[cfg_attr(not(target_os = "android"), link(name = "libEGL.so.1", kind = "dylib", modifiers = "+verbatim"))]
extern "C" {
    fn eglGetDisplay(native: Handle) -> Handle;
    fn eglInitialize(display: Handle, major: *mut i32, minor: *mut i32) -> u32;
    fn eglChooseConfig(display: Handle, attributes: *const i32, configs: *mut Handle, size: i32, count: *mut i32) -> u32;
    fn eglCreateContext(display: Handle, config: Handle, share: Handle, attributes: *const i32) -> Handle;
    fn eglCreateWindowSurface(display: Handle, config: Handle, window: Handle, attributes: *const i32) -> Handle;
    fn eglCreatePbufferSurface(display: Handle, config: Handle, attributes: *const i32) -> Handle;
    fn eglDestroySurface(display: Handle, surface: Handle) -> u32;
    fn eglDestroyContext(display: Handle, context: Handle) -> u32;
    fn eglMakeCurrent(display: Handle, draw: Handle, read: Handle, context: Handle) -> u32;
    fn eglQuerySurface(display: Handle, surface: Handle, attribute: i32, value: *mut i32) -> u32;
    fn eglSwapBuffers(display: Handle, surface: Handle) -> u32;
    fn eglGetError() -> i32;
}

#[cfg_attr(target_os = "android", link(name = "GLESv3"))]
#[cfg_attr(not(target_os = "android"), link(name = "libGLESv2.so.2", kind = "dylib", modifiers = "+verbatim"))]
extern "C" {
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glScissor(x: i32, y: i32, w: i32, h: i32);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glEnable(cap: u32);
    fn glDisable(cap: u32);
    fn glBlendFunc(src: u32, dst: u32);
    fn glGetIntegerv(name: u32, value: *mut i32);
    fn glPixelStorei(name: u32, value: i32);
    fn glCreateShader(kind: u32) -> u32;
    fn glShaderSource(shader: u32, count: i32, sources: *const *const c_char, lengths: *const i32);
    fn glCompileShader(shader: u32);
    fn glCreateProgram() -> u32;
    fn glAttachShader(program: u32, shader: u32);
    fn glLinkProgram(program: u32);
    fn glGetProgramiv(program: u32, name: u32, value: *mut i32);
    fn glGetProgramInfoLog(program: u32, size: i32, length: *mut i32, log: *mut c_char);
    fn glGetShaderInfoLog(shader: u32, size: i32, length: *mut i32, log: *mut c_char);
    fn glUseProgram(program: u32);
    fn glGetUniformLocation(program: u32, name: *const c_char) -> i32;
    fn glUniform4f(location: i32, x: f32, y: f32, z: f32, w: f32);
    fn glGenTextures(count: i32, textures: *mut u32);
    fn glBindTexture(target: u32, texture: u32);
    fn glTexParameteri(target: u32, name: u32, value: i32);
    fn glTexImage2D(target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, kind: u32, pixels: *const c_void);
    fn glCompressedTexImage2D(target: u32, level: i32, internal: u32, w: i32, h: i32, border: i32, size: i32, data: *const c_void);
    fn glGenBuffers(count: i32, buffers: *mut u32);
    fn glBindBuffer(target: u32, buffer: u32);
    fn glBufferData(target: u32, size: isize, data: *const c_void, usage: u32);
    fn glEnableVertexAttribArray(index: u32);
    fn glVertexAttribPointer(index: u32, size: i32, kind: u32, normalized: u8, stride: i32, offset: *const c_void);
    fn glDrawArrays(mode: u32, first: i32, count: i32);
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, pixels: *mut c_void);
    fn glGetError() -> u32;
}

const EGL_NONE: i32 = 0x3038;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_FLOAT: u32 = 0x1406;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_TRIANGLES: u32 = 4;
const GL_SCISSOR_TEST: u32 = 0x0C11;
const GL_BLEND: u32 = 0x0BE2;
const GL_LINEAR: i32 = 0x2601;
const GL_CLAMP_TO_EDGE: i32 = 0x812F;
const GL_COMPRESSED_RGB8_ETC2: u32 = 0x9274;

/// An EGL display, an ES 3 context and at most one surface (the activity window, or an
/// off-screen buffer for the headless harness).
pub struct Egl {
    display: Handle,
    config: Handle,
    context: Handle,
    surface: Handle,
}

impl Egl {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let display = eglGetDisplay(std::ptr::null_mut());
            if eglInitialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return Err(format!("eglInitialize failed: {:#x}", eglGetError()));
            }
            // RGB888, OpenGL ES 3; window surfaces on the phone, off-screen buffers elsewhere.
            let surface_kind = if cfg!(target_os = "android") { 0x4 } else { 0x1 };
            let wanted = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3033, surface_kind, 0x3040, 0x40, EGL_NONE];
            let (mut config, mut count) = (std::ptr::null_mut(), 0);
            eglChooseConfig(display, wanted.as_ptr(), &mut config, 1, &mut count);
            if count == 0 {
                return Err("no EGL config for OpenGL ES 3".into());
            }
            let context = eglCreateContext(display, config, std::ptr::null_mut(), [0x3098, 3, EGL_NONE].as_ptr());
            if context.is_null() {
                return Err(format!("eglCreateContext failed: {:#x}", eglGetError()));
            }
            Ok(Self { display, config, context, surface: std::ptr::null_mut() })
        }
    }

    fn attach(&mut self, surface: Handle) -> Result<(), String> {
        unsafe {
            self.detach();
            if surface.is_null() || eglMakeCurrent(self.display, surface, surface, self.context) == 0 {
                return Err(format!("EGL surface failed: {:#x}", eglGetError()));
            }
            self.surface = surface;
            Ok(())
        }
    }

    /// Renders into a native window (`ANativeWindow*`) from now on.
    pub fn attach_window(&mut self, window: *mut c_void) -> Result<(), String> {
        self.attach(unsafe { eglCreateWindowSurface(self.display, self.config, window, std::ptr::null()) })
    }

    /// Renders into an off-screen buffer from now on.
    pub fn attach_offscreen(&mut self, width: i32, height: i32) -> Result<(), String> {
        let size = [0x3057, width, 0x3056, height, EGL_NONE];
        self.attach(unsafe { eglCreatePbufferSurface(self.display, self.config, size.as_ptr()) })
    }

    /// Lets go of the surface; the context and everything uploaded to it stay alive.
    pub fn detach(&mut self) {
        unsafe {
            if !self.surface.is_null() {
                eglMakeCurrent(self.display, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                eglDestroySurface(self.display, self.surface);
                self.surface = std::ptr::null_mut();
            }
        }
    }

    pub fn has_surface(&self) -> bool {
        !self.surface.is_null()
    }

    pub fn size(&self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        unsafe {
            eglQuerySurface(self.display, self.surface, 0x3057, &mut w);
            eglQuerySurface(self.display, self.surface, 0x3056, &mut h);
        }
        (w, h)
    }

    /// Presents the frame; blocks until the display's next refresh.
    pub fn swap(&self) {
        unsafe { eglSwapBuffers(self.display, self.surface) };
    }
}

impl Drop for Egl {
    /// Frees the context and with it every texture and buffer; the process may live on
    /// after the activity is gone and must not keep the basemap in GPU memory.
    fn drop(&mut self) {
        self.detach();
        unsafe { eglDestroyContext(self.display, self.context) };
    }
}

const MAP_VERTEX: &str = "#version 300 es
uniform vec4 view; // xy scale, zw offset: world -> clip
layout(location = 0) in vec2 pos;
layout(location = 1) in vec2 uv;
out vec2 v_uv;
void main() { v_uv = uv; gl_Position = vec4(pos * view.xy + view.zw, 0.0, 1.0); }";

const MAP_FRAGMENT: &str = "#version 300 es
precision mediump float;
uniform sampler2D tex;
in vec2 v_uv;
out vec4 color;
void main() { color = vec4(texture(tex, v_uv).rgb, 1.0); }";

const UI_VERTEX: &str = "#version 300 es
uniform vec4 view; // xy screen size, zw atlas size
layout(location = 0) in vec2 pos;
layout(location = 1) in vec2 uv;
layout(location = 2) in vec3 shape;
layout(location = 3) in vec4 tint;
out vec2 v_uv;
out vec3 v_shape;
out vec4 v_tint;
void main() {
    v_uv = shape.z < 0.0 ? uv / view.zw : uv;
    v_shape = shape;
    v_tint = tint;
    gl_Position = vec4(pos.x / view.x * 2.0 - 1.0, 1.0 - pos.y / view.y * 2.0, 0.0, 1.0);
}";

/// Coverage comes from a distance: sampled from the glyph atlas, or computed for a rounded box.
const UI_FRAGMENT: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
in vec2 v_uv;
in vec3 v_shape;
in vec4 v_tint;
out vec4 color;
void main() {
    float coverage;
    if (v_shape.z < 0.0) {
        coverage = (texture(tex, v_uv).r - 0.5 + v_shape.y) * v_shape.x + 0.5;
    } else {
        vec2 q = abs(v_uv) - v_shape.xy + v_shape.z;
        coverage = 0.5 - (length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - v_shape.z);
    }
    color = vec4(v_tint.rgb, v_tint.a * clamp(coverage, 0.0, 1.0));
}";

unsafe fn program(vertex: &str, fragment: &str) -> Result<(u32, i32), String> {
    let program = glCreateProgram();
    for (kind, source) in [(0x8B31, vertex), (0x8B30, fragment)] {
        let shader = glCreateShader(kind);
        let source = CString::new(source).expect("shader source");
        glShaderSource(shader, 1, &source.as_ptr(), std::ptr::null());
        glCompileShader(shader);
        glAttachShader(program, shader);
    }
    glLinkProgram(program);
    let mut linked = 0;
    glGetProgramiv(program, 0x8B82, &mut linked);
    if linked == 0 {
        // The link log names the failing stage; a compile error also shows up in the shader logs.
        let mut log = vec![0u8; 2048];
        let mut length = 0;
        glGetProgramInfoLog(program, 1024, &mut length, log.as_mut_ptr().cast());
        for shader in 1..16 {
            let mut more = 0;
            glGetShaderInfoLog(shader, 256, &mut more, log[length as usize..].as_mut_ptr().cast());
            length += more;
        }
        return Err(format!("shader: {}", String::from_utf8_lossy(&log[..length as usize])));
    }
    glUseProgram(program);
    Ok((program, glGetUniformLocation(program, c"view".as_ptr())))
}

unsafe fn texture(filter: i32) -> u32 {
    let mut id = 0;
    glGenTextures(1, &mut id);
    glBindTexture(GL_TEXTURE_2D, id);
    glTexParameteri(GL_TEXTURE_2D, 0x2801, filter); // minification
    glTexParameteri(GL_TEXTURE_2D, 0x2800, GL_LINEAR); // magnification
    glTexParameteri(GL_TEXTURE_2D, 0x2802, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, 0x2803, GL_CLAMP_TO_EDGE);
    id
}

unsafe fn attribute(index: u32, size: i32, kind: u32, stride: usize, offset: usize) {
    glEnableVertexAttribArray(index);
    glVertexAttribPointer(index, size, kind, (kind == GL_UNSIGNED_BYTE) as u8, stride as i32, offset as *const c_void);
}

pub struct Renderer {
    map_program: (u32, i32),
    ui_program: (u32, i32),
    /// NW, NE, SW, SE quarters of the basemap.
    map_textures: [u32; 4],
    atlas_texture: u32,
    atlas_size: (u32, u32),
    map_buffer: u32,
    ui_buffer: u32,
}

impl Renderer {
    /// Uploads the basemap (`map.bin`, see `bake`) and the glyph atlas. Needs a current context.
    pub fn new(map: &[u8], font: &Font) -> Result<Self, String> {
        if map.len() < 12 || &map[..4] != b"LMAP" {
            return Err("map.bin is missing or damaged".into());
        }
        let word = |i: usize| u32::from_le_bytes(map[i..i + 4].try_into().unwrap()) as usize;
        let (base, levels) = (word(4), word(8));
        unsafe {
            let mut limit = 0;
            glGetIntegerv(0x0D33, &mut limit); // largest texture this GPU takes
            let mut data = &map[12..];
            let mut map_textures = [0; 4];
            for id in &mut map_textures {
                *id = texture(0x2703); // trilinear
                let mut uploaded = 0;
                for level in 0..levels {
                    let size = base >> level;
                    let bytes = size.div_ceil(4).pow(2) * 8;
                    if bytes > data.len() {
                        return Err("map.bin is truncated".into());
                    }
                    // A GPU with a small texture limit simply starts at a coarser level.
                    if size as i32 <= limit {
                        glCompressedTexImage2D(GL_TEXTURE_2D, uploaded, GL_COMPRESSED_RGB8_ETC2, size as i32, size as i32, 0, bytes as i32, data.as_ptr().cast());
                        uploaded += 1;
                    }
                    data = &data[bytes..];
                }
                glTexParameteri(GL_TEXTURE_2D, 0x813D, uploaded - 1); // no levels beyond the baked ones
            }

            let atlas_texture = texture(GL_LINEAR);
            glPixelStorei(0x0CF5, 1); // rows of single bytes are not 4-aligned
            let (w, h) = font.atlas_size;
            glTexImage2D(GL_TEXTURE_2D, 0, 0x8229, w as i32, h as i32, 0, 0x1903, GL_UNSIGNED_BYTE, font.atlas.as_ptr().cast());

            // One quad per map quarter: world position and texture coordinate.
            let mut quads: Vec<f32> = Vec::new();
            let (half_w, half_h) = ((EAST - WEST) / 2.0, (NORTH - SOUTH) / 2.0);
            for q in 0..4 {
                let (x, y) = (WEST + (q % 2) as f32 * half_w, NORTH - (q / 2) as f32 * half_h);
                for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    quads.extend([x + cx * half_w, y - cy * half_h, cx, cy]);
                }
            }
            let mut buffers = [0; 2];
            glGenBuffers(2, buffers.as_mut_ptr());
            glBindBuffer(GL_ARRAY_BUFFER, buffers[0]);
            glBufferData(GL_ARRAY_BUFFER, (quads.len() * 4) as isize, quads.as_ptr().cast(), 0x88E4);

            let renderer = Self {
                map_program: program(MAP_VERTEX, MAP_FRAGMENT)?,
                ui_program: program(UI_VERTEX, UI_FRAGMENT)?,
                map_textures,
                atlas_texture,
                atlas_size: font.atlas_size,
                map_buffer: buffers[0],
                ui_buffer: buffers[1],
            };
            glBlendFunc(0x0302, 0x0303); // straight alpha
            match glGetError() {
                0 => Ok(renderer),
                error => Err(format!("OpenGL setup error {error:#x}")),
            }
        }
    }

    /// Draws the basemap under `camera`, then the display list on top.
    pub fn render(&self, (width, height): (i32, i32), camera: &Camera, draw: &Draw) {
        unsafe {
            glViewport(0, 0, width, height);
            glDisable(GL_SCISSOR_TEST);
            glClearColor(0.09, 0.224, 0.29, 1.0); // the basemap's own margin colour
            glClear(0x4000);

            glDisable(GL_BLEND);
            glUseProgram(self.map_program.0);
            let (sx, sy) = (camera.zoom * 2.0 / width as f32, camera.zoom * 2.0 / height as f32);
            glUniform4f(self.map_program.1, sx, sy, -camera.x * sx, -camera.y * sy);
            glBindBuffer(GL_ARRAY_BUFFER, self.map_buffer);
            attribute(0, 2, GL_FLOAT, 16, 0);
            attribute(1, 2, GL_FLOAT, 16, 8);
            for (q, texture) in self.map_textures.iter().enumerate() {
                glBindTexture(GL_TEXTURE_2D, *texture);
                glDrawArrays(GL_TRIANGLES, q as i32 * 6, 6);
            }

            glEnable(GL_BLEND);
            glUseProgram(self.ui_program.0);
            glUniform4f(self.ui_program.1, width as f32, height as f32, self.atlas_size.0 as f32, self.atlas_size.1 as f32);
            glBindTexture(GL_TEXTURE_2D, self.atlas_texture);
            glBindBuffer(GL_ARRAY_BUFFER, self.ui_buffer);
            let stride = std::mem::size_of::<Vertex>();
            glBufferData(GL_ARRAY_BUFFER, (draw.verts.len() * stride) as isize, draw.verts.as_ptr().cast(), 0x88E0);
            attribute(0, 2, GL_FLOAT, stride, 0);
            attribute(1, 2, GL_FLOAT, stride, 8);
            attribute(2, 3, GL_FLOAT, stride, 16);
            attribute(3, 4, GL_UNSIGNED_BYTE, stride, 28);

            // Runs of vertices between scissor changes.
            let mut start = 0;
            let ends = draw.clips.iter().map(|c| c.0).chain([draw.verts.len()]);
            let clips = [None].into_iter().chain(draw.clips.iter().map(|c| c.1));
            for (end, clip) in ends.zip(clips) {
                match clip {
                    Some(r) => {
                        glEnable(GL_SCISSOR_TEST);
                        glScissor(r.x as i32, height - (r.y + r.h) as i32, r.w as i32, r.h as i32);
                    }
                    None => glDisable(GL_SCISSOR_TEST),
                }
                glDrawArrays(GL_TRIANGLES, start as i32, (end - start) as i32);
                start = end;
            }
        }
    }

    /// Reads the current frame back as RGB rows, top first.
    pub fn read_pixels(&self, (width, height): (i32, i32)) -> Vec<u8> {
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        unsafe { glReadPixels(0, 0, width, height, 0x1908, GL_UNSIGNED_BYTE, rgba.as_mut_ptr().cast()) };
        let rows = rgba.chunks(width as usize * 4).rev();
        rows.flat_map(|row| row.chunks(4).flat_map(|p| &p[..3])).copied().collect()
    }
}
