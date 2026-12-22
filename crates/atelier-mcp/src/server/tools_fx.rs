//! Procedural VFX, skeletal rig, and smart part-attach MCP tools.

use atelier_core::document::AttachOptions;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use serde_json::{Value, json};

use super::params::*;
use super::{Atelier, img_result, res};

fn resolve_vfx_spec(
    preset: Option<&str>,
    spec: Option<&Value>,
) -> Result<atelier_vfx::VfxSpec, String> {
    if let Some(raw) = spec {
        let parsed: atelier_vfx::VfxSpec =
            serde_json::from_value(raw.clone()).map_err(|e| format!("invalid VFX spec: {e}"))?;
        atelier_vfx::validate_spec(&parsed)?;
        Ok(parsed)
    } else if let Some(name) = preset {
        atelier_vfx::preset_spec(name)
    } else {
        Err("provide either 'preset' or 'spec'".into())
    }
}

fn resolve_rig_spec(
    preset: Option<&str>,
    spec: Option<&Value>,
) -> Result<atelier_rig::RigSpec, String> {
    if let Some(raw) = spec {
        let parsed: atelier_rig::RigSpec =
            serde_json::from_value(raw.clone()).map_err(|e| format!("invalid rig spec: {e}"))?;
        atelier_rig::validate_rig(&parsed)?;
        Ok(parsed)
    } else if let Some(name) = preset {
        atelier_rig::preset_spec(name)
    } else {
        Err("provide either 'preset' or 'spec'".into())
    }
}

#[tool_router(router = fx_router, vis = "pub(crate)")]
impl Atelier {
    #[tool(
        description = "List built-in procedural VFX presets and available rig presets."
    )]
    pub(crate) fn vfx_presets(&self, Parameters(_p): Parameters<VfxPresets>) -> CallToolResult {
        res(Ok(json!({
            "vfx_presets": atelier_vfx::list_presets(),
            "rig_presets": atelier_rig::list_presets(),
        })))
    }

    #[tool(
        description = "Render a procedural VFX spec or preset, run all 22 craft checks, persist it as a document, and return an inline 2x strip PNG."
    )]
    pub(crate) fn vfx_build(&self, Parameters(p): Parameters<VfxBuild>) -> CallToolResult {
        img_result((|| {
            let spec = resolve_vfx_spec(p.preset.as_deref(), p.spec.as_ref())?;
            let built = atelier_vfx::build_vfx(&spec)?;
            let mut doc = built.rendered.to_document()?;
            let doc_id = self.studio().save_new_document(&mut doc)?;
            let png = atelier_studio::encode_png_scaled(&built.rendered.sprite_strip(), 2)?;
            Ok((
                png,
                json!({
                    "doc_id": doc_id,
                    "name": built.rendered.name,
                    "width": built.rendered.w,
                    "height": built.rendered.h,
                    "frames": built.rendered.frames_rgba.len(),
                    "palette_colors": built.rendered.palette.len(),
                    "audit": built.audit,
                }),
            ))
        })())
    }

    #[tool(description = "Run all 22 deterministic craft checks on a VFX spec or preset without persisting a document.")]
    pub(crate) fn vfx_audit(&self, Parameters(p): Parameters<VfxAudit>) -> CallToolResult {
        res((|| {
            let spec = resolve_vfx_spec(p.preset.as_deref(), p.spec.as_ref())?;
            let report = atelier_vfx::audit_vfx(&spec)?;
            serde_json::to_value(report).map_err(|e| e.to_string())
        })())
    }

    #[tool(
        description = "Render a 2D skeletal rig spec or preset with RotSprite and socket inheritance, audit consistency, persist it, and return an inline 2x strip PNG."
    )]
    pub(crate) fn rig_build(&self, Parameters(p): Parameters<RigBuild>) -> CallToolResult {
        img_result((|| {
            let spec = resolve_rig_spec(p.preset.as_deref(), p.spec.as_ref())?;
            let built = atelier_rig::build_rig(&spec)?;
            let mut doc = built.rendered.to_document()?;
            let doc_id = self.studio().save_new_document(&mut doc)?;
            let png = atelier_studio::encode_png_scaled(&built.rendered.sprite_strip(), 2)?;
            Ok((
                png,
                json!({
                    "doc_id": doc_id,
                    "name": built.rendered.name,
                    "width": built.rendered.w,
                    "height": built.rendered.h,
                    "frames": built.rendered.frames.len(),
                    "palette_colors": built.rendered.palette.len(),
                    "audit": built.audit,
                }),
            ))
        })())
    }

    #[tool(description = "Run deterministic palette, alpha, pivot, volume, loop, and cycle audits on a rig spec or preset.")]
    pub(crate) fn rig_audit(&self, Parameters(p): Parameters<RigAudit>) -> CallToolResult {
        res((|| {
            let spec = resolve_rig_spec(p.preset.as_deref(), p.spec.as_ref())?;
            let built = atelier_rig::build_rig(&spec)?;
            serde_json::to_value(built.audit).map_err(|e| e.to_string())
        })())
    }

    #[tool(
        description = "Attach a part or VFX document onto a base document socket with optional canvas expansion, event triggering, and timeline subdivision."
    )]
    pub(crate) fn doc_attach_part(&self, Parameters(p): Parameters<DocAttachPart>) -> CallToolResult {
        res(self.studio().doc_attach_part(
            p.doc_id.as_str(),
            p.part_doc_id.as_str(),
            p.tag.as_deref(),
            p.socket.as_deref(),
            p.offset.unwrap_or([0, 0]),
            AttachOptions {
                expand_canvas: p.expand.unwrap_or(false),
                start_frame: p.start_frame,
                on_event: p.on_event,
                sync_timeline: p.sync_timeline.unwrap_or(false),
                ..Default::default()
            },
        ))
    }
}
