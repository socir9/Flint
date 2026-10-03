import test from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { NativeLiveKitDriver } from "../dist/test-exports.mjs";

function fixture() {
  const frames = [],
    sources = [],
    tracks = [];
  let captures = 0,
    stopped = 0,
    unpublishes = 0,
    release;
  class Room extends EventEmitter {
    remoteParticipants = new Map();
    localParticipant = {
      identity: "me",
      trackPublications: new Map(),
      publishTrack: async () => ({ sid: "microphone" }),
      unpublishTrack: async () => {
        unpublishes++;
      },
    };
    async connect() {}
    async disconnect() {}
  }
  class AudioSource {
    constructor() {
      sources.push(this);
    }
    async captureFrame(frame) {
      frames.push(frame);
    }
    async close() {
      this.closed = true;
    }
  }
  const rtc = {
    Room,
    AudioSource,
    AudioFrame: class {
      constructor(data) {
        this.data = data;
      }
    },
    LocalAudioTrack: {
      createAudioTrack: () => {
        const track = {
          close: async () => {
            track.closed = true;
          },
        };
        tracks.push(track);
        return track;
      },
    },
    TrackPublishOptions: class {
      constructor(options) {
        Object.assign(this, options);
      }
    },
    TrackSource: { SOURCE_MICROPHONE: 1, SOURCE_CAMERA: 2, SOURCE_SCREENSHARE: 3 },
    RoomEvent: Object.fromEntries(
      [
        "ParticipantConnected",
        "ParticipantDisconnected",
        "TrackPublished",
        "TrackUnpublished",
        "TrackMuted",
        "TrackUnmuted",
        "TrackSubscribed",
        "TrackUnsubscribed",
        "Reconnecting",
        "Reconnected",
        "Disconnected",
        "ActiveSpeakersChanged",
      ].map((name) => [name, name]),
    ),
  };
  const driver = new NativeLiveKitDriver(rtc, async () => {
    captures++;
    return {
      stop: () => {
        stopped++;
        release?.();
      },
      frames: (async function* () {
        yield new Int16Array(480).fill(16000);
        await new Promise((resolve) => {
          release = resolve;
        });
      })(),
    };
  });
  return { driver, frames, sources, tracks, counts: () => ({ captures, stopped, unpublishes }) };
}

test("native microphone captures only on request, gates PCM, and closes every owned resource", async () => {
  const { driver, frames, sources, tracks, counts } = fixture();
  await driver.connect("wss://fixture.invalid", "fake");
  assert.equal(counts().captures, 0);
  await driver.setMicrophoneGate(false);
  assert.equal(await driver.setMicrophoneEnabled(true), true);
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(frames.length, 1);
  assert.ok(frames[0].data.every((sample) => sample === 0));
  assert.equal(await driver.setMicrophoneEnabled(false), false);
  assert.deepEqual(counts(), { captures: 1, stopped: 1, unpublishes: 1 });
  assert.equal(sources[0].closed, true);
  assert.equal(tracks[0].closed, true);
  await driver.disconnect();
  assert.equal(await driver.setMicrophoneEnabled(true), false);
});

test("unsupported native capture cannot report successful camera or screen sharing", async () => {
  const { driver, counts } = fixture();
  await assert.rejects(driver.setCameraEnabled(true), /not implemented/);
  await assert.rejects(driver.setScreenShareEnabled(true), /not implemented/);
  assert.equal(counts().captures, 0);
  await driver.disconnect();
});
