use crate::models::Nv12Frame;
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext};
use std::sync::{Arc, Mutex};

/// Hardware-accelerated OpenGL NV12 -> RGB (BT.709) video renderer.
/// Uploads raw Y (GL_R8) and interleaved UV (GL_RG8) planes directly to the GPU
/// with zero CPU color conversion and zero CPU scaling.
pub struct GlVideoRenderer {
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    tex_y: glow::Texture,
    tex_uv: glow::Texture,
    u_tex_y: Option<glow::UniformLocation>,
    u_tex_uv: Option<glow::UniformLocation>,
    tex_dims: (u32, u32),
    uploaded_seq: u64,
}

impl GlVideoRenderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let shader_ver = ShaderVersion::get(gl);
        let version_header = if shader_ver.is_embedded() {
            "#version 300 es\nprecision mediump float;\n"
        } else {
            "#version 140\n"
        };

        let vert_src = format!(
            "{version_header}
            in vec2 a_pos;
            in vec2 a_uv;
            out vec2 v_uv;
            void main() {{
                v_uv = a_uv;
                gl_Position = vec4(a_pos, 0.0, 1.0);
            }}"
        );

        // BT.709 HDTV limited-range NV12 -> sRGB fragment shader
        let frag_src = format!(
            "{version_header}
            uniform sampler2D u_tex_y;
            uniform sampler2D u_tex_uv;
            in vec2 v_uv;
            out vec4 frag_color;
            void main() {{
                float y_raw = texture(u_tex_y, v_uv).r;
                vec2 uv_raw = texture(u_tex_uv, v_uv).rg;
                float y = max((y_raw - 0.0627451) * 1.16438356, 0.0);
                float cb = uv_raw.r - 0.5;
                float cr = uv_raw.g - 0.5;
                float r = y + 1.5748 * cr;
                float g = y - 0.187324 * cb - 0.468124 * cr;
                float b = y + 1.8556 * cb;
                frag_color = vec4(clamp(vec3(r, g, b), 0.0, 1.0), 1.0);
            }}"
        );

        unsafe {
            let program = gl.create_program().map_err(|e| e.to_string())?;
            let vs = compile_shader(gl, glow::VERTEX_SHADER, &vert_src)?;
            let fs = compile_shader(gl, glow::FRAGMENT_SHADER, &frag_src)?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.bind_attrib_location(program, 0, "a_pos");
            gl.bind_attrib_location(program, 1, "a_uv");
            gl.link_program(program);
            gl.detach_shader(program, vs);
            gl.detach_shader(program, fs);
            gl.delete_shader(vs);
            gl.delete_shader(fs);

            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(format!("OpenGL shader link hatası: {log}"));
            }

            let u_tex_y = gl.get_uniform_location(program, "u_tex_y");
            let u_tex_uv = gl.get_uniform_location(program, "u_tex_uv");

            // Fullscreen quad triangle strip: [pos_x, pos_y, uv_x, uv_y]
            let vertices: [f32; 16] = [
                -1.0, -1.0, 0.0, 1.0, // bottom-left
                1.0, -1.0, 1.0, 1.0, // bottom-right
                -1.0, 1.0, 0.0, 0.0, // top-left
                1.0, 1.0, 1.0, 0.0, // top-right
            ];
            let vert_bytes: &[u8] = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(&vertices),
            );

            let vao = gl.create_vertex_array().map_err(|e| e.to_string())?;
            let vbo = gl.create_buffer().map_err(|e| e.to_string())?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vert_bytes, glow::STATIC_DRAW);

            let stride = (4 * std::mem::size_of::<f32>()) as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(
                1,
                2,
                glow::FLOAT,
                false,
                stride,
                (2 * std::mem::size_of::<f32>()) as i32,
            );
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_vertex_array(None);

            let tex_y = create_plane_texture(gl)?;
            let tex_uv = create_plane_texture(gl)?;

            tracing::info!(
                "OpenGL NV12 GPU video shader hazır (GLSL: {:?})",
                shader_ver
            );

            Ok(Self {
                program,
                vao,
                vbo,
                tex_y,
                tex_uv,
                u_tex_y,
                u_tex_uv,
                tex_dims: (0, 0),
                uploaded_seq: 0,
            })
        }
    }

    pub fn paint(&mut self, gl: &glow::Context, frame: &Nv12Frame) {
        let w = frame.width;
        let h = frame.height;
        if w == 0 || h == 0 {
            return;
        }
        let y_len = Nv12Frame::y_len(w, h);
        let total_needed = Nv12Frame::byte_len(w, h);
        if frame.data.len() < total_needed {
            return;
        }
        let (uv_w, uv_h) = Nv12Frame::uv_dims(w, h);

        unsafe {
            gl.disable(glow::BLEND);

            if self.uploaded_seq != frame.seq {
                gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                let realloc = self.tex_dims != (w, h);

                // Upload Y plane (GL_R8)
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_y));
                let y_slice = &frame.data[..y_len];
                if realloc {
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::R8 as i32,
                        w as i32,
                        h as i32,
                        0,
                        glow::RED,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(y_slice)),
                    );
                } else {
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        0,
                        w as i32,
                        h as i32,
                        glow::RED,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(y_slice)),
                    );
                }

                // Upload interleaved UV plane (GL_RG8)
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_uv));
                let uv_slice = &frame.data[y_len..total_needed];
                if realloc {
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RG8 as i32,
                        uv_w as i32,
                        uv_h as i32,
                        0,
                        glow::RG,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(uv_slice)),
                    );
                } else {
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        0,
                        uv_w as i32,
                        uv_h as i32,
                        glow::RG,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(uv_slice)),
                    );
                }

                self.tex_dims = (w, h);
                self.uploaded_seq = frame.seq;
            }

            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_y));
            gl.uniform_1_i32(self.u_tex_y.as_ref(), 0);

            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_uv));
            gl.uniform_1_i32(self.u_tex_uv.as_ref(), 1);

            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    pub fn destroy(&mut self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.tex_y);
            gl.delete_texture(self.tex_uv);
            gl.delete_buffer(self.vbo);
            gl.delete_vertex_array(self.vao);
            gl.delete_program(self.program);
        }
    }

    pub fn create_paint_callback(
        renderer: Arc<Mutex<GlVideoRenderer>>,
        rect: egui::Rect,
        frame: Arc<Nv12Frame>,
    ) -> egui::PaintCallback {
        egui::PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |_info, painter| {
                if let Ok(mut r) = renderer.lock() {
                    r.paint(painter.gl(), &frame);
                }
            })),
        }
    }
}

unsafe fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    src: &str,
) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(shader_type).map_err(|e| e.to_string())?;
    gl.shader_source(shader, src);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(format!("OpenGL shader derleme hatası: {log}"));
    }
    Ok(shader)
}

unsafe fn create_plane_texture(gl: &glow::Context) -> Result<glow::Texture, String> {
    let tex = gl.create_texture().map_err(|e| e.to_string())?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MIN_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MAG_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_S,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_T,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.bind_texture(glow::TEXTURE_2D, None);
    Ok(tex)
}
