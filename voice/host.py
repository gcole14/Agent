"""Companion GPU inference host, loaded only by the managed worker."""
import asyncio
import io
import os
import secrets
from contextlib import asynccontextmanager

import librosa
import soundfile as sf
import torch
from fastapi import FastAPI, Header, HTTPException, Request, Depends
from pydantic import BaseModel, Field

_gpu_lock = asyncio.Lock()
_model = None
WHISPER = "openai/whisper-large-v3-turbo"


class TTSRequest(BaseModel):
    text: str = Field(min_length=1, max_length=4096)
    voice: str = "jarvis"


def _verify_auth(authorization: str = Header("")):
    if not secrets.compare_digest(authorization, "Bearer " + os.environ["VOICE_WORKER_TOKEN"]):
        raise HTTPException(401)


def load():
    global _model, processor, whisper
    if not torch.cuda.is_available():
        raise RuntimeError("Companion voice needs a CUDA-capable NVIDIA GPU and driver.")
    from chatterbox.tts_turbo import ChatterboxTurboTTS
    from transformers import WhisperForConditionalGeneration, WhisperProcessor
    _model = ChatterboxTurboTTS.from_pretrained(device="cuda")
    processor = WhisperProcessor.from_pretrained(WHISPER)
    whisper = WhisperForConditionalGeneration.from_pretrained(
        WHISPER, dtype=torch.float16).to("cuda").eval()


@asynccontextmanager
async def lifespan(app):
    await asyncio.to_thread(load)
    yield


app = FastAPI(lifespan=lifespan, docs_url=None, redoc_url=None, openapi_url=None)


@app.get("/health", dependencies=[Depends(_verify_auth)])
def health():
    return {"status": "ok", "stt_available": True}


@torch.inference_mode()
def _generate_wav_sync(text, path):
    audio = _model.generate(text, audio_prompt_path=path)
    buf = io.BytesIO()
    sf.write(buf, audio.squeeze().float().cpu().numpy(), _model.sr, format="WAV", subtype="PCM_16")
    return buf.getvalue()


@torch.inference_mode()
def transcribe(data):
    audio, rate = sf.read(io.BytesIO(data), dtype="float32", always_2d=True)
    mono = librosa.resample(audio.mean(axis=1), orig_sr=rate, target_sr=16000)
    inputs = processor(mono, sampling_rate=16000, return_tensors="pt", return_attention_mask=True)
    ids = whisper.generate(inputs.input_features.to("cuda", torch.float16),
                           attention_mask=inputs.attention_mask.to("cuda"),
                           language="en", task="transcribe", no_repeat_ngram_size=3)
    return processor.batch_decode(ids, skip_special_tokens=True)[0].strip()


@app.post("/stt", dependencies=[Depends(_verify_auth)])
async def stt(request: Request):
    data = await request.body()
    async with _gpu_lock:
        return {"text": await asyncio.to_thread(transcribe, data)}
