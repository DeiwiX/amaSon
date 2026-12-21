-- [PROPUESTA · RF-135, RN-26] Visibilidad durante todo el reparto con el umbral por defecto.
UPDATE nucleo_parametro
SET valor = '0',
    descripcion = 'Con menos de estas paradas antes de la suya, quien tenga el número de seguimiento ve la furgoneta en el mapa; 0, durante todo el reparto (RF-135, PI-110).'
WHERE clave = 'reparto.paradas_ver_posicion' AND valor = '7';
