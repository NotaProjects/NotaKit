// SPDX-License-Identifier: GPL-3.0-or-later
// NotaKit adapter for Polyphone's unmodified web player.
#include "webplayer.cpp"
#include <set>
#include <algorithm>

WEBPLAYER_EXPORT const char* openBank(const char* path) {
    std::string error;
    s_player->opened.reset(SynthSoundfontFile::open(std::filesystem::path(path), error));
    if (!s_player->opened) return setError(error.empty() ? "Cannot open sound bank" : error);
    return play(s_player->opened);
}

WEBPLAYER_EXPORT int count() { return s_player->opened->getPresetCount(); }
WEBPLAYER_EXPORT int program(int index) {
    auto p = s_player->opened->getPresetAt(index);
    return p->getBankNumber() * 128 + p->getPresetNumber();
}
WEBPLAYER_EXPORT const char* label(int index) {
    static std::string name;
    auto f = s_player->opened;
    name = f->getPresetName(f->getPresetAt(index)->getIndex());
    return name.c_str();
}

static RangesType keys(ISynthZone* zone, RangesType fallback) {
    return zone && zone->getAttributeSet()[champ_keyRange]
        ? zone->getAttributeValues()[champ_keyRange].rValue : fallback;
}

// Only decode samples that can actually sound on this key.
WEBPLAYER_EXPORT int prepareKey(int index, int key) {
    auto f = s_player->opened;
    auto preset = f->getPresetAt(index);
    RangesType all{};
    all.byHi = 127;
    std::set<int> samples;
    for (int i = 0; i < preset->getZoneCount(); ++i) {
        auto z = preset->getZone(i);
        if (!z->isPlayable() || !z->getAttributeSet()[champ_instrument]) continue;
        auto a = keys(z, keys(preset->getGlobalZone(), all));
        if (key < a.byLo || key > a.byHi) continue;
        auto ins = f->getSynthInstrument(z->getAttributeValues()[champ_instrument].wValue);
        if (!ins) continue;
        for (int j = 0; j < ins->getZoneCount(); ++j) {
            auto r = ins->getZone(j);
            if (!r->isPlayable() || !r->getAttributeSet()[champ_sampleID]) continue;
            auto b = keys(r, keys(ins->getGlobalZone(), all));
            if (key >= b.byLo && key <= b.byHi) samples.insert(r->getAttributeValues()[champ_sampleID].wValue);
        }
    }
    for (int id : samples) {
        auto sample = f->getSynthSample(id);
        if (!sample || (!sample->loadData() && (!f->loadNextSample() || !sample->loadData()))) return -1;
    }
    return samples.size();
}

WEBPLAYER_EXPORT void startKey(int index, int key, int velocity) {
    s_player->core->stop(true, true);
    s_player->channels->forgetKeys();
    for (int i = 0; i < 24 && pp_get_voice_count(); ++i) pp_render(1024);
    s_player->channels->setChannel(CHANNEL, s_player->sf2Index, program(index));
    pp_note_on(key, velocity);
}
