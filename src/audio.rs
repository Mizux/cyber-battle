use bevy::audio::{PlaybackMode, Volume};
use bevy::prelude::*;

use crate::{AppSystems, save_data::SaveData};

pub(super) fn plugin(app: &mut App) {
    app.add_message::<PlaySfxEvent>()
        .add_message::<MusicCommand>()
        .add_systems(
            Update,
            (handle_play_sfx, handle_music_commands, sync_audio_volumes).after(AppSystems::Update),
        );
}

/// Music bus baseline from `default_bus_layout.tres` (-3.11963 dB ≈ 0.698 linear).
pub const MUSIC_BUS_BASE_GAIN: f32 = 0.69826;

/// Marker component for music [`AudioPlayer`] entities (supports volume sync and fade-out).
#[derive(Component, Reflect)]
#[reflect(Component)]
pub struct MusicTrack {
    pub base_gain: f32,
    pub fading_out: bool,
    pub fade_timer: f32,
    pub fade_duration: f32,
}

/// Marker component for sound effect [`AudioPlayer`] entities.
#[derive(Component, Reflect)]
#[reflect(Component)]
pub struct SfxTrack {
    pub base_gain: f32,
}

#[derive(Message, Debug, Clone)]
pub struct PlaySfxEvent {
    pub source: Handle<AudioSource>,
    pub volume_db: f32,
    pub speed: f32,
}

impl PlaySfxEvent {
    pub fn new(source: Handle<AudioSource>) -> Self {
        Self {
            source,
            volume_db: 0.0,
            speed: 1.0,
        }
    }

    pub fn with_db(source: Handle<AudioSource>, volume_db: f32) -> Self {
        Self {
            source,
            volume_db,
            speed: 1.0,
        }
    }
}

#[derive(Message, Debug, Clone)]
pub enum MusicCommand {
    Play {
        source: Handle<AudioSource>,
        volume_db: f32,
    },
    Stop,
    FadeOut(f32),
}

pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

fn handle_play_sfx(
    mut commands: Commands,
    mut events: MessageReader<PlaySfxEvent>,
    save_data: Res<SaveData>,
) {
    let sfx_volume = save_data.effective_sfx_volume();
    for ev in events.read() {
        if !save_data.sound_effects_enabled {
            continue;
        }
        let base_gain = db_to_linear(ev.volume_db).min(2.5);
        let gain = (base_gain * sfx_volume).max(0.0);
        commands.spawn((
            AudioPlayer::new(ev.source.clone()),
            PlaybackSettings {
                mode: PlaybackMode::Despawn,
                volume: Volume::Linear(gain),
                speed: ev.speed,
                ..default()
            },
            SfxTrack { base_gain },
        ));
    }
}

fn handle_music_commands(
    mut commands: Commands,
    mut events: MessageReader<MusicCommand>,
    save_data: Res<SaveData>,
    mut existing_q: Query<(Entity, &mut MusicTrack)>,
) {
    for cmd in events.read() {
        match cmd {
            MusicCommand::Play { source, volume_db } => {
                for (entity, _) in &existing_q {
                    commands.entity(entity).despawn();
                }
                let base_gain = db_to_linear(*volume_db) * MUSIC_BUS_BASE_GAIN;
                let gain = (base_gain * save_data.effective_music_volume()).max(0.0);
                commands.spawn((
                    AudioPlayer::new(source.clone()),
                    PlaybackSettings {
                        mode: PlaybackMode::Loop,
                        volume: Volume::Linear(gain),
                        ..default()
                    },
                    MusicTrack {
                        base_gain,
                        fading_out: false,
                        fade_timer: 0.0,
                        fade_duration: 0.9,
                    },
                ));
            }
            MusicCommand::Stop => {
                for (entity, _) in &existing_q {
                    commands.entity(entity).despawn();
                }
            }
            MusicCommand::FadeOut(duration) => {
                for (_, mut track) in &mut existing_q {
                    if !track.fading_out {
                        track.fading_out = true;
                        track.fade_timer = 0.0;
                        track.fade_duration = duration.max(0.05);
                    }
                }
            }
        }
    }
}

fn sync_audio_volumes(
    mut commands: Commands,
    time: Res<Time>,
    save_data: Res<SaveData>,
    mut music_q: Query<(Entity, &mut MusicTrack, &mut AudioSink)>,
    mut sfx_q: Query<(&SfxTrack, &mut AudioSink), Without<MusicTrack>>,
) {
    for (entity, mut track, mut sink) in &mut music_q {
        let mut factor = 1.0;
        if track.fading_out {
            track.fade_timer += time.delta_secs();
            factor = (1.0 - track.fade_timer / track.fade_duration).clamp(0.0, 1.0);
            if track.fade_timer >= track.fade_duration {
                commands.entity(entity).despawn();
                continue;
            }
        }
        let gain = (track.base_gain * save_data.effective_music_volume() * factor).max(0.0);
        sink.set_volume(Volume::Linear(gain));
    }

    if save_data.is_changed() {
        let sfx_volume = save_data.effective_sfx_volume();
        for (track, mut sink) in &mut sfx_q {
            let gain = (track.base_gain * sfx_volume).max(0.0);
            sink.set_volume(Volume::Linear(gain));
        }
    }
}
