import { bytesDeDataUrl, medidasReducidas, prepararFoto } from './foto-justificante';

/** Foto del justificante de la entrega fallida (RF-136, hoja del cliente del 21 dic 2026). */
describe('foto del justificante', () => {
  it('reduce el lado mayor a 1600 px sin agrandar las fotos pequeñas', () => {
    expect(medidasReducidas(4000, 3000)).toEqual({ ancho: 1600, alto: 1200 });
    expect(medidasReducidas(1200, 4800)).toEqual({ ancho: 400, alto: 1600 });
    expect(medidasReducidas(800, 600)).toEqual({ ancho: 800, alto: 600 });
  });

  it('cuenta los bytes de una data URL en base64', () => {
    expect(bytesDeDataUrl('data:image/png;base64,QUJD')).toBe(3);
    expect(bytesDeDataUrl('data:image/png;base64,QUI=')).toBe(2);
    expect(bytesDeDataUrl('data:image/png;base64,QQ==')).toBe(1);
  });

  it('solo admite JPEG, PNG o WebP', async () => {
    const gif = new File([new Uint8Array([0x47, 0x49, 0x46, 0x38])], 'aviso.gif', { type: 'image/gif' });
    await expect(prepararFoto(gif)).rejects.toThrow('JPEG, PNG o WebP');
  });

  it('si el navegador no puede reducirla, manda la original como data URL', async () => {
    const png = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])], 'aviso.png', { type: 'image/png' });
    const url = await prepararFoto(png);
    expect(url.startsWith('data:image/')).toBe(true);
  });
});
